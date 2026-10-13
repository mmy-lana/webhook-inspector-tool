use crate::errors::{ok, created, AppError, Envelope};
use crate::models::*;
use crate::state::AppState;
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::StatusCode,
    Json,
};use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct ListBinsQuery {
    pub page: Option<i64>,
    pub limit: Option<i64>,
}

pub async fn create_bin(
    State(state): State<AppState>,
    ConnectInfo(addr): axum::extract::ConnectInfo<std::net::SocketAddr>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Result<Envelope<Bin>, AppError> {
    // Bin-creation payloads capped at 64 KiB.
    if body.len() > 64 * 1024 {
        return Err(AppError::PayloadTooLarge { limit_bytes: 64 * 1024 });
    }
    let ip = crate::services::slug::resolve_client_ip(addr, &headers);
    state
        .limiter
        .check(&format!("bin-create:{ip}"), 10, 60)
        .await
        .map_err(|retry| AppError::RateLimited { retry_after_secs: retry })?;

    let input: CreateBinInput = if body.is_empty() {
        CreateBinInput { name: None, ttl_seconds: None, max_requests: None, custom_suffix: None }
    } else {
        serde_json::from_slice(&body).map_err(|e| AppError::validation(format!("invalid JSON body: {e}")))?
    };

    let mut conn = state.db.lock().await;
    let bin = crate::store::insert_bin(
        &mut conn,
        input.name.filter(|n| !n.trim().is_empty()).map(|n| n.trim().to_string()),
        input.ttl_seconds.unwrap_or(86_400),
        input.max_requests.unwrap_or(500),
        input.custom_suffix.as_deref(),
        &state.config.public_base_url,
    )?;
    Ok(created(bin))
}

/// Constant-time equality for token comparison (prevents timing side channels).
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Fail-closed guard for the aggregate bin listing: the per-bin security model
/// is unguessable CSPRNG slugs, so a public global list that enumerates every
/// bin (and thereby every capture URL) must be protected. When `ADMIN_TOKEN`
/// is set, callers must present it via `Authorization: Bearer` or
/// `x-admin-token` (constant-time compare). When it is unset the endpoint is
/// rejected unless the operator opted in with `ALLOW_UNKEYED_ADMIN=true`
/// (local development only).
fn require_list_admin(headers: &axum::http::HeaderMap) -> Result<(), AppError> {
    let expected = std::env::var("ADMIN_TOKEN").ok().filter(|t| !t.is_empty());
    let Some(expected) = expected else {
        let allow_unkeyed = std::env::var("ALLOW_UNKEYED_ADMIN")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);
        if allow_unkeyed {
            return Ok(());
        }
        return Err(AppError::unauthorized(
            "bin listing disabled: set ADMIN_TOKEN (or ALLOW_UNKEYED_ADMIN=true for local development)",
        ));
    };
    let provided = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.to_string())
        .or_else(|| {
            headers
                .get("x-admin-token")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_string())
        });
    match provided {
        Some(p) if ct_eq(p.as_bytes(), expected.as_bytes()) => Ok(()),
        _ => Err(AppError::unauthorized("missing or invalid admin token")),
    }
}

pub async fn list_bins(
    State(state): State<AppState>,
    headers: axum::http::HeaderMap,
    Query(q): Query<ListBinsQuery>,
) -> Result<Envelope<serde_json::Value>, AppError> {
    require_list_admin(&headers)?;
    let conn = state.db.lock().await;
    let bins = crate::store::list_bins(&conn, q.page.unwrap_or(1), q.limit.unwrap_or(50))?;
    let meta_total = bins.len() as u64;
    Ok(ok(json!({
        "bins": bins,
        "page": q.page.unwrap_or(1),
        "limit": q.limit.unwrap_or(50),
        "total": meta_total
    })))
}

pub async fn get_bin(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Envelope<Bin>, AppError> {
    let conn = state.db.lock().await;
    let mut bin = crate::store::get_bin(&conn, &slug)?;
    bin.capture_url = Some(format!("{}/hook/{}", state.config.public_base_url, bin.slug));
    Ok(ok(bin))
}

pub async fn patch_bin(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    body: axum::body::Bytes,
) -> Result<Envelope<Bin>, AppError> {
    if body.len() > 64 * 1024 {
        return Err(AppError::PayloadTooLarge { limit_bytes: 64 * 1024 });
    }
    let patch: PatchBinInput = if body.is_empty() {
        PatchBinInput::default()
    } else {
        serde_json::from_slice(&body).map_err(|e| AppError::validation(format!("invalid JSON body: {e}")))?
    };
    let conn = state.db.lock().await;
    let bin = crate::store::patch_bin(
        &conn,
        &slug,
        crate::store::PatchBin {
            name: patch.name,
            is_locked: patch.is_locked,
            ttl_seconds: patch.ttl_seconds,
            max_requests: patch.max_requests,
        },
    )?;
    Ok(ok(bin))
}

pub async fn delete_bin(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<StatusCode, AppError> {
    {
        let conn = state.db.lock().await;
        crate::store::delete_bin(&conn, &slug)?;
    }
    state.hub.remove(&slug).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn clear_bin(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Envelope<ClearResult>, AppError> {
    let bin_id;
    {
        let conn = state.db.lock().await;
        let bin = crate::store::get_bin(&conn, &slug)?;
        bin_id = bin.id.clone();
    }
    let deleted = {
        let conn = state.db.lock().await;
        crate::store::clear_bin(&conn, &slug)?
    };
    state
        .hub
        .publish(crate::state::CaptureEvent::BinCleared { slug })
        .await;
    let _ = bin_id;
    Ok(ok(ClearResult { deleted }))
}
