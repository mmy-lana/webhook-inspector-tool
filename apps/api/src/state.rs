use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, Mutex};

/// Events broadcast on a per-slug channel for SSE subscribers.
#[derive(Debug, Clone)]
pub enum CaptureEvent {
    Capture { slug: String, summary: crate::models::RequestSummary },
    BinCleared { slug: String },
    BinExpired { slug: String },
}

/// In-memory broadcast hub keyed by bin slug (single-replica assumption).
pub struct BroadcastHub {
    channels: Mutex<HashMap<String, broadcast::Sender<CaptureEvent>>>,
}

impl BroadcastHub {
    pub fn new() -> Self {
        BroadcastHub { channels: Mutex::new(HashMap::new()) }
    }

    pub async fn sender(&self, slug: &str) -> broadcast::Sender<CaptureEvent> {
        let mut map = self.channels.lock().await;
        map.entry(slug.to_string())
            .or_insert_with(|| broadcast::channel(256).0)
            .clone()
    }

    /// Non-blocking publish; lagging subscribers miss frames and heal via cursor.
    pub async fn publish(&self, event: CaptureEvent) {
        let slug = match &event {
            CaptureEvent::Capture { slug, .. } => slug,
            CaptureEvent::BinCleared { slug } => slug,
            CaptureEvent::BinExpired { slug } => slug,
        };
        let tx = self.sender(slug).await;
        let _ = tx.send(event.clone());
        // Mirror to the dashboard-wide channel.
        let all = self.sender("__all__").await;
        let _ = all.send(event);
    }

    pub async fn remove(&self, slug: &str) {
        self.channels.lock().await.remove(slug);
    }
}

/// Simple sliding-window rate limiter keyed by client IP + scope.
pub struct RateLimiter {
    windows: Mutex<HashMap<String, Vec<std::time::Instant>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        RateLimiter { windows: Mutex::new(HashMap::new()) }
    }

    /// Returns Ok(()) if allowed, Err(retry_after_secs) if limited.
    pub async fn check(&self, key: &str, limit: u32, window_secs: u64) -> Result<(), u64> {
        let mut map = self.windows.lock().await;
        let now = std::time::Instant::now();
        let window = std::time::Duration::from_secs(window_secs);
        let entry = map.entry(key.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < window);
        if entry.len() >= limit as usize {
            let oldest = entry.first().copied().unwrap_or(now);
            let elapsed = now.duration_since(oldest).as_secs();
            return Err(window_secs.saturating_sub(elapsed).max(1));
        }
        entry.push(now);
        // Opportunistic cleanup so the map does not grow without bound.
        if map.len() > 10_000 {
            map.retain(|_, v| !v.is_empty());
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct AppConfig {
    pub listen_addr: String,
    pub database_url: String,
    pub public_base_url: String,
    pub cors_origins: Vec<String>,
    pub body_limit_bytes: i64,
    pub max_body_bytes: i64,
    pub seed_demo: bool,
    pub app_env: String,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let fe_port = std::env::var("FE_PORT").unwrap_or_else(|_| "5112".into());
        let api_port = std::env::var("API_PORT").unwrap_or_else(|_| "8112".into());
        let cors = std::env::var("CORS_ORIGIN")
            .unwrap_or_else(|_| format!("http://localhost:{fe_port}"));
        let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "file:local.db".into());
        let public_base_url = std::env::var("PUBLIC_BASE_URL")
            .unwrap_or_else(|_| format!("http://localhost:{api_port}"));
        let body_limit: i64 = std::env::var("BODY_LIMIT_BYTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2 * 1024 * 1024);
        let max_body: i64 = std::env::var("MAX_BODY_BYTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10 * 1024 * 1024);
        AppConfig {
            listen_addr: format!("0.0.0.0:{api_port}"),
            database_url,
            public_base_url,
            cors_origins: cors.split(',').map(|s| s.trim().to_string()).collect(),
            body_limit_bytes: body_limit.clamp(1, max_body),
            max_body_bytes: max_body,
            seed_demo: std::env::var("SEED_DEMO").ok().as_deref() == Some("true"),
            app_env: std::env::var("APP_ENV").unwrap_or_else(|_| "development".into()),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<rusqlite::Connection>>,
    pub hub: Arc<BroadcastHub>,
    pub limiter: Arc<RateLimiter>,
    pub config: Arc<AppConfig>,
    pub http: reqwest::Client,
}
