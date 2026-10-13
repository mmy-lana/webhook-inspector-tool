use crate::models::*;
use crate::state::{AppState, CaptureEvent};
use crate::store::{self, NewRequest};
use axum::{
    body::Bytes,
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, HeaderName, StatusCode},
    response::IntoResponse,
    Json,
};
use serde_json::{json, Map};

const HOP_BY_HOP: &[&str] = &["connection", "transfer-encoding", "keep-alive", "proxy-connection", "upgrade"];

/// Catch-all capture handler for any method on /hook/:slug (root path).
pub async fn capture_root(
    state: State<AppState>,
    addr: ConnectInfo<std::net::SocketAddr>,
    Path(slug): Path<String>,
    method: axum::http::Method,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
    body: Bytes,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    capture_inner(state, addr, slug, String::new(), method, headers, raw_query, body).await
}

/// Catch-all capture handler for any method on /hook/:slug/*rest.
pub async fn capture_sub(
    state: State<AppState>,
    addr: ConnectInfo<std::net::SocketAddr>,
    Path((slug, rest)): Path<(String, String)>,
    method: axum::http::Method,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
    body: Bytes,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    capture_inner(state, addr, slug, rest, method, headers, raw_query, body).await
}

async fn capture_inner(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<std::net::SocketAddr>,
    slug: String,
    rest: String,
    method: axum::http::Method,
    headers: HeaderMap,
    raw_query: axum::extract::RawQuery,
    body: Bytes,
) -> Result<impl IntoResponse, (StatusCode, Json<serde_json::Value>)> {
    let path_suffix = if rest.is_empty() { "/".to_string() } else { format!("/{rest}") };

    // 1. Resolve bin.
    let bin = {
        let conn = state.db.lock().await;
        match store::get_bin(&conn, &slug) {
            Ok(b) => b,
            Err(_) => {
                return Err((
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": { "code": "not_found", "message": "bin not found" } })),
                ))
            }
        }
    };

    // 2. Locked / expired -> 410 Gone (plain JSON, no envelope for webhook senders).
    if bin.is_locked || store::is_bin_expired(&bin) {
        return Err((
            StatusCode::GONE,
            Json(json!({ "error": "bin expired or locked" })),
        ));
    }

    let client_ip = crate::services::slug::resolve_client_ip(addr, &headers);

    // 3. Rate limit (per-IP global ceiling + per-bin allowance). Rejected
    //    attempts are still captured so users can see throttled hits.
    let mut disposition_rate_limited = false;
    if state
        .limiter
        .check(&format!("capture:{client_ip}"), 240, 60)
        .await
        .is_err()
        || state
            .limiter
            .check(&format!("capture:{slug}:{client_ip}"), 120, 60)
            .await
            .is_err()
    {
        disposition_rate_limited = true;
    }

    // 4. Read raw body with configured soft limit; truncate (do not reject)
    //    so webhook senders get a real 200. Oversize bodies are stored as
    //    truncated stubs; past the hard cap the body is dropped entirely.
    let soft_limit = state.config.body_limit_bytes as usize;
    let hard_limit = state.config.max_body_bytes as usize;
    let mut body_bytes = body.to_vec();
    let declared_size: Option<i64> = headers
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok());
    let mut truncated = false;
    if body_bytes.len() > hard_limit {
        body_bytes.truncate(0);
        truncated = true;
    } else if body_bytes.len() > soft_limit {
        body_bytes.truncate(soft_limit);
        truncated = true;
    }

    // 5. Build record.
    let content_type = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string());
    let user_agent = headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    // Headers: ordered map, duplicates comma-joined, hop-by-hop flagged.
    let mut headers_obj = Map::new();
    let mut hop_hits: Vec<&str> = Vec::new();
    for (name, value) in headers.iter() {
        let key = name.as_str().to_string();
        let val = value.to_str().unwrap_or("").to_string();
        headers_obj
            .entry(key)
            .and_modify(|existing: &mut serde_json::Value| {
                if let Some(arr) = existing.as_array_mut() {
                    arr.push(serde_json::Value::String(val.clone()));
                }
            })
            .or_insert_with(|| serde_json::Value::Array(vec![serde_json::Value::String(val)]));
        if HOP_BY_HOP.contains(&name.as_str()) {
            if !hop_hits.contains(&name.as_str()) {
                hop_hits.push(name.as_str());
            }
        }
    }
    // Flatten single-element arrays to plain strings (duplicate names stay arrays -> comma-joined below).
    let mut headers_flat = Map::new();
    for (k, v) in headers_obj {
        if let Some(arr) = v.as_array() {
            let joined = arr
                .iter()
                .filter_map(|x| x.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            headers_flat.insert(k, serde_json::Value::String(joined));
        }
    }
    if !hop_hits.is_empty() {
        headers_flat.insert(
            "__hopByHop".into(),
            serde_json::Value::String(hop_hits.join(",")),
        );
    }
    // Truncate overlong fields at 8 KiB with an ellipsis marker.
    truncate_json_strings(&mut headers_flat, 8 * 1024);

    // Query: pairs into { key: [values...] }, order preserved.
    let mut query_obj: serde_json::Map<String, serde_json::Value> = Map::new();
    if let Some(qs) = raw_query.0 {
        for pair in qs.split('&') {
            if pair.is_empty() {
                continue;
            }
            let mut parts = pair.splitn(2, '=');
            let k = decode_component(parts.next().unwrap_or(""));
            let v = decode_component(parts.next().unwrap_or(""));
            query_obj
                .entry(k)
                .or_insert_with(|| serde_json::Value::Array(vec![]))
                .as_array_mut()
                .map(|a| a.push(serde_json::Value::String(v)));
        }
    }

    // Body encoding decision from raw bytes.
    let (body_opt, encoding) = if truncated && body_bytes.is_empty() && hard_limit < body.len() {
        (None, BodyEncoding::None)
    } else if body_bytes.is_empty() {
        (None, BodyEncoding::None)
    } else if std::str::from_utf8(&body_bytes).is_ok() {
        (Some(body_bytes.clone()), BodyEncoding::Utf8)
    } else {
        (Some(body_bytes.clone()), BodyEncoding::Base64)
    };

    let new_req = NewRequest {
        bin: &bin,
        method: method.as_str().to_uppercase(),
        path: path_suffix,
        query_json: serde_json::Value::Object(query_obj),
        headers_json: serde_json::Value::Object(headers_flat),
        body: body_opt,
        body_encoding: encoding,
        content_type,
        body_truncated: truncated,
        declared_size,
        source_ip: Some(client_ip.clone()),
        user_agent,
        replay_of: None,
    };

    let (id, seq, received_at) = {
        let mut conn = state.db.lock().await;
        match store::insert_request(&mut conn, &new_req) {
            Ok(v) => v,
            Err(e) => {
                tracing::error!(error = %e, "capture insert failed");
                return Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": { "code": "internal", "message": "failed to store capture" } })),
                ));
            }
        }
    };

    // 7. Broadcast summary (non-blocking; lagging subscribers heal via cursor).
    let summary = RequestSummary {
        id,
        bin_id: bin.id.clone(),
        method: new_req.method.clone(),
        path: new_req.path.clone(),
        content_type: new_req.content_type.clone(),
        size_bytes: body.len() as i64,
        body_truncated: truncated,
        source_ip: Some(client_ip),
        received_at,
        seq,
        replay_of: None,
    };
    state
        .hub
        .publish(CaptureEvent::Capture { slug: slug.clone(), summary })
        .await;

    // 8. Fast 200 to the webhook sender.
    let mut response = StatusCode::OK.into_response();
    let disposition = if disposition_rate_limited {
        "rate-limited"
    } else if truncated {
        "stored-truncated"
    } else {
        "stored"
    };
    response.headers_mut().insert(
        HeaderName::from_static("x-wi-disposition"),
        axum::http::HeaderValue::from_static(disposition),
    );
    Ok(response)
}

fn decode_component(s: &str) -> String {
    percent_encoding::percent_decode_str(&s.replace('+', " "))
        .decode_utf8_lossy()
        .to_string()
}

fn truncate_json_strings(value: &mut serde_json::Map<String, serde_json::Value>, max: usize) {
    for (_, v) in value.iter_mut() {
        if let Some(s) = v.as_str() {
            if s.len() > max {
                *v = serde_json::Value::String(format!("{}__truncated", &s[..max]));
            }
        }
    }
}
