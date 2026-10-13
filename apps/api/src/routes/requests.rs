use crate::errors::{ok, AppError, Envelope};
use crate::models::*;
use crate::state::AppState;
use crate::store;
use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct ListRequestsQuery {
    pub after: Option<i64>,
    pub limit: Option<i64>,
    pub method: Option<String>,
    pub q: Option<String>,
}

/// GET /api/bins/:slug/requests — summaries ordered by seq desc, with cursor.
pub async fn list_requests(
    State(state): State<AppState>,
    Path(slug): Path<String>,
    Query(q): Query<ListRequestsQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let conn = state.db.lock().await;
    let bin = store::get_bin(&conn, &slug)?;
    let requests = store::list_requests(
        &conn,
        &bin.id,
        q.after,
        q.limit.unwrap_or(50),
        q.method.as_deref(),
        q.q.as_deref(),
    )?;
    let total = store::count_requests(&conn, &bin.id)?;
    let cursor = requests.first().map(|r| r.seq.to_string());
    let mut resp = ok(requests);
    resp.body.meta.cursor = cursor;
    resp.body.meta.total = Some(total);
    Ok(Json(serde_json::to_value(resp.body).unwrap_or(serde_json::Value::Null)))
}

/// GET /api/requests/:id — full captured request.
pub async fn get_request(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Envelope<CapturedRequest>, AppError> {
    let conn = state.db.lock().await;
    Ok(ok(store::get_request_full(&conn, &id)?))
}

/// DELETE /api/requests/:id
pub async fn delete_request(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let conn = state.db.lock().await;
    store::delete_request(&conn, &id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/requests/:id/curl — reconstruct a curl command from the capture.
pub async fn curl_export(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Envelope<CurlExport>, AppError> {
    let conn = state.db.lock().await;
    let req = store::get_request_full(&conn, &id)?;
    let bin = store::get_bin_by_id(&conn, &req.bin_id)?;
    Ok(ok(CurlExport {
        command: build_curl(&req, &state.config.public_base_url, &bin.slug),
    }))
}

/// POST /api/requests/:id/replay
pub async fn replay_request(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<std::net::SocketAddr>,
    headers: axum::http::HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Result<Envelope<ReplayResult>, AppError> {
    if body.len() > 64 * 1024 {
        return Err(AppError::PayloadTooLarge { limit_bytes: 64 * 1024 });
    }
    let client_ip = crate::services::slug::resolve_client_ip(addr, &headers);
    state
        .limiter
        .check(&format!("replay:{client_ip}"), 10, 60)
        .await
        .map_err(|retry| AppError::RateLimited { retry_after_secs: retry })?;
    let input: ReplayInput = if body.is_empty() {
        return Err(AppError::validation("targetUrl is required"));
    } else {
        serde_json::from_slice(&body).map_err(|e| AppError::validation(format!("invalid JSON body: {e}")))?
    };
    if !input.target_url.starts_with("http://") && !input.target_url.starts_with("https://") {
        return Err(AppError::validation("targetUrl must be http(s)"));
    }
    let allow_private = std::env::var("REPLAY_ALLOW_PRIVATE")
        .map(|v| v == "true")
        .unwrap_or(true);

    let original = {
        let conn = state.db.lock().await;
        store::get_request_full(&conn, &id)?
    };
    let bin = {
        let conn = state.db.lock().await;
        store::get_bin_by_id(&conn, &original.bin_id)?
    };

    let slug_for_bin = bin.slug.clone();
    let result = crate::services::replay::execute_replay(
        &state.http,
        &original,
        &input,
        allow_private,
    )
    .await;

    // Store the replay outcome as a new capture row in the bin.
    let (method, body_bytes, content_type, headers_json) = match &result {
        Ok(replay) => (
            input
                .method
                .clone()
                .unwrap_or_else(|| original.method.clone())
                .to_uppercase(),
            input
                .body_override
                .as_ref()
                .map(|b| b.clone().into_bytes())
                .or(original.body_text.as_ref().map(|t| t.clone().into_bytes())),
            original.content_type.clone(),
            serde_json::json!({
                "__replay": {
                    "targetUrl": replay.target_url,
                    "status": replay.status,
                    "durationMs": replay.duration_ms,
                    "error": replay.error
                }
            }),
        ),
        Err(err) => (
            input
                .method
                .clone()
                .unwrap_or_else(|| original.method.clone())
                .to_uppercase(),
            None,
            original.content_type.clone(),
            serde_json::json!({ "__replay": { "targetUrl": input.target_url, "error": err } }),
        ),
    };

    let body_encoding = if body_bytes.as_ref().is_some_and(|b| std::str::from_utf8(b).is_ok()) {
        BodyEncoding::Utf8
    } else if body_bytes.is_some() {
        BodyEncoding::Base64
    } else {
        BodyEncoding::None
    };
    let new_req = store::NewRequest {
        bin: &bin,
        method,
        path: format!("/__replay/{}", input.target_url),
        query_json: serde_json::json!({}),
        headers_json,
        body: body_bytes,
        body_encoding,
        content_type,
        body_truncated: false,
        declared_size: None,
        source_ip: Some("replay".into()),
        user_agent: Some("webhook-inspector-replay".into()),
        replay_of: Some(original.id.clone()),
    };
    let (new_id, _seq, _ts) = {
        let mut conn = state.db.lock().await;
        store::insert_request(&mut conn, &new_req)?
    };
    let _ = slug_for_bin;

    match result {
        Ok(mut replay) => {
            replay.request_id = new_id;
            Ok(ok(replay))
        }
        Err(err) => Ok(ok(ReplayResult {
            request_id: new_id,
            target_url: input.target_url,
            status: 0,
            duration_ms: 0,
            response_headers: serde_json::json!({}),
            response_body_preview: String::new(),
            error: Some(err),
        })),
    }
}

/// Build a curl command: capture URL with query, headers (skipping hop-by-hop
/// and pseudo `__` keys), and body (utf8 only; binary bodies noted as a comment).
pub fn build_curl(req: &CapturedRequest, public_base_url: &str, bin_slug: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (k, vals) in req.query.as_object().into_iter().flatten() {
        for v in vals.as_array().into_iter().flatten().filter_map(|x| x.as_str()) {
            parts.push(format!("{}={}", encode(k), encode(v)));
        }
    }
    let query = if parts.is_empty() {
        String::new()
    } else {
        format!("?{}", parts.join("&"))
    };
    let url = format!("{public_base_url}/hook/{bin_slug}{}{query}", req.path);

    let mut cmd = format!("curl -X {}", req.method);
    let hop = ["connection", "transfer-encoding", "keep-alive", "content-length", "host"];
    for (k, v) in req.headers.as_object().into_iter().flatten() {
        if k.starts_with("__") || hop.contains(&k.to_lowercase().as_str()) {
            continue;
        }
        if let Some(v) = v.as_str() {
            cmd.push_str(&format!(" \\\n  --header {}", shell_quote(&format!("{k}: {v}"))));
        }
    }
    if req.body_truncated {
        cmd.push_str(" \\\n  # body truncated at capture size limit");
    }
    if let Some(text) = &req.body_text {
        if !text.is_empty() {
            cmd.push_str(&format!(" \\\n  --data-raw {}", shell_quote(text)));
        }
    } else if req.body_encoding == BodyEncoding::Base64 {
        cmd.push_str(" \\\n  # body was binary — export via the download action and pass with --data-binary");
    }
    cmd.push_str(&format!(" \\\n  {}", shell_quote(&url)));
    cmd
}

fn encode(s: &str) -> String {
    percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}
