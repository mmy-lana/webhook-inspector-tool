mod db;
mod errors;
mod models;
mod routes;
mod services;
mod state;
mod store;

use axum::{
    routing::{any, get, post},
    Router,
};
use state::{AppState, AppConfig};
use std::sync::Arc;
use tokio::sync::Mutex;
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowHeaders, AllowMethods, AllowOrigin},
    limit::RequestBodyLimitLayer,
    trace::TraceLayer,
};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "webhook_inspector_api=info,tower_http=info".into()),
        )
        .json()
        .init();

    let config = AppConfig::from_env();
    let conn = db::open(&config).expect("failed to open database");
    db::migrate(&conn).expect("failed to run migrations");
    if config.seed_demo && config.app_env != "production" {
        let base = config.public_base_url.clone();
        db::seed_demo(&conn, &base).expect("failed to seed demo data");
    }

    let app_state = AppState {
        db: Arc::new(Mutex::new(conn)),
        hub: Arc::new(state::BroadcastHub::new()),
        limiter: Arc::new(state::RateLimiter::new()),
        config: Arc::new(config.clone()),
        http: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("failed to build http client"),
    };

    // Explicit CORS: only the configured FE origins, standard methods, and
    // short-circuited preflights. allow_credentials(false).
    let origins: Vec<axum::http::HeaderValue> = config
        .cors_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods(AllowMethods::list([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ]))
        .allow_headers(AllowHeaders::list([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
            axum::http::header::HeaderName::from_static("x-requested-with"),
        ]))
        .allow_credentials(false);

    // Hard cap on request bodies (soft-limit truncation happens in the
    // capture handler so webhook senders still get a real 200).
    let body_limit = RequestBodyLimitLayer::new(config.max_body_bytes.max(1024) as usize);

    let api_routes = Router::new()
        .route("/health", get(routes::health::health))
        .route(
            "/bins",
            post(routes::bins::create_bin).get(routes::bins::list_bins),
        )
        .route(
            "/bins/{slug}",
            get(routes::bins::get_bin)
                .patch(routes::bins::patch_bin)
                .delete(routes::bins::delete_bin),
        )
        .route("/bins/{slug}/clear", post(routes::bins::clear_bin))
        .route("/bins/{slug}/requests", get(routes::requests::list_requests))
        .route(
            "/requests/{id}",
            get(routes::requests::get_request).delete(routes::requests::delete_request),
        )
        .route("/requests/{id}/curl", get(routes::requests::curl_export))
        .route("/requests/{id}/replay", post(routes::requests::replay_request))
        .route("/events", get(routes::events::events_all))
        .route("/events/{slug}", get(routes::events::events));

    let app = Router::new()
        .nest("/api", api_routes)
        .route("/hook/{slug}", any(routes::capture::capture_root))
        .route("/hook/{slug}/{*rest}", any(routes::capture::capture_sub))
        .layer(body_limit)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(CatchPanicLayer::new())
        .with_state(app_state.clone());

    spawn_retention_task(app_state);

    let listener = tokio::net::TcpListener::bind(&config.listen_addr)
        .await
        .expect("failed to bind listen address");
    tracing::info!(addr = %config.listen_addr, "webhook-inspector-api listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .expect("server error");
}

/// Retention cleanup: every 5 minutes delete bins past `expires_at` or whose
/// `last_activity_at + ttl_seconds` has passed (cascades to requests), and
/// orphan request rows older than the 7-day global hard cap.
fn spawn_retention_task(state: AppState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            let now = chrono::Utc::now();

            // Phase 1 (no awaits while holding the connection): find expired bins.
            let expired: Vec<(String, String)> = {
                let conn = state.db.lock().await;
                let Ok(mut stmt) = conn.prepare(
                    "SELECT id, slug, expires_at, ttl_seconds, last_activity_at FROM bins",
                ) else {
                    continue;
                };
                let rows = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, i64>(3)?,
                        r.get::<_, Option<String>>(4)?,
                    ))
                });
                match rows {
                    Ok(rows) => rows
                        .filter_map(Result::ok)
                        .filter(|(_, _, expires_at, ttl, last_activity)| {
                            let ts_expired = expires_at
                                .as_ref()
                                .and_then(|e| chrono::DateTime::parse_from_rfc3339(e).ok())
                                .map(|e| e.with_timezone(&chrono::Utc) < now)
                                .unwrap_or(false);
                            let ttl_expired = last_activity
                                .as_ref()
                                .and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
                                .map(|a| {
                                    a.with_timezone(&chrono::Utc)
                                        + chrono::Duration::seconds(*ttl)
                                        < now
                                })
                                .unwrap_or(false);
                            ts_expired || ttl_expired
                        })
                        .map(|(id, slug, ..)| (id, slug))
                        .collect(),
                    Err(_) => Vec::new(),
                }
            };

            // Phase 2: broadcast expiry events, then delete (no open borrows).
            for (id, slug) in expired {
                state
                    .hub
                    .publish(state::CaptureEvent::BinExpired { slug: slug.clone() })
                    .await;
                let conn = state.db.lock().await;
                match conn.execute("DELETE FROM bins WHERE id = ?1", [&id]) {
                    Ok(n) if n > 0 => {
                        tracing::info!(slug = %slug, "retention: removed expired bin");
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!(error = %e, "retention: delete failed"),
                }
                drop(conn);
            }

            // Phase 3: orphan request rows older than the 7-day hard cap.
            let cutoff = (now - chrono::Duration::days(7))
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
            let conn = state.db.lock().await;
            if let Err(e) = conn.execute("DELETE FROM requests WHERE created_at < ?1", [&cutoff]) {
                tracing::warn!(error = %e, "retention: orphan cleanup failed");
            }
        }
    });
}
