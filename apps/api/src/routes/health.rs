use crate::errors::{ok, AppError, Envelope};
use crate::models::HealthStatus;
use crate::state::AppState;
use axum::extract::State;

/// GET /api/health — liveness + readiness (db ping).
pub async fn health(State(state): State<AppState>) -> Result<Envelope<HealthStatus>, AppError> {
    let db_up = {
        let conn = state.db.lock().await;
        conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0)).is_ok()
    };
    if db_up {
        Ok(ok(HealthStatus { ok: true, db: "up" }))
    } else {
        Err(AppError::Internal { message: "database unavailable".into() })
    }
}
