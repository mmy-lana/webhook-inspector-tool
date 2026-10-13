use crate::models::{CapturedRequest, HeaderPair, ReplayInput};
use std::collections::HashMap;
use std::time::Instant;

const HOP_BY_HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailers",
    "transfer-encoding",
    "upgrade",
];

/// Headers never forwarded from the original capture on replay.
const NEVER_FORWARD: &[&str] = &["host", "cookie", "content-length"];

fn is_private_ip(host: &str) -> bool {
    let host = host
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("")
        .split('@')
        .last()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host == "0.0.0.0"
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host == "[::1]"
        || host == "::1"
        // 169.254.0.0/16 link-local and 172.16-31.x.x
        || host.starts_with("169.254.")
        || host
            .strip_prefix("172.")
            .and_then(|rest| rest.split('.').next())
            .and_then(|o| o.parse::<u8>().ok())
            .map(|o| (16..=31).contains(&o))
            .unwrap_or(false)
}

/// Execute a replay of a captured request against `input.target_url`.
/// Never forwards Host, Cookie or hop-by-hop headers from the capture.
pub async fn execute_replay(
    client: &reqwest::Client,
    original: &CapturedRequest,
    input: &ReplayInput,
    allow_private: bool,
) -> Result<crate::models::ReplayResult, String> {
    if !allow_private && is_private_ip(&input.target_url) {
        return Err("replay target blocked by SSRF guard (private/loopback address)".into());
    }

    let method = input
        .method
        .clone()
        .unwrap_or_else(|| original.method.clone())
        .to_uppercase();
    let http_method = reqwest::Method::from_bytes(method.as_bytes())
        .map_err(|_| format!("invalid HTTP method: {method}"))?;

    let drop_headers: Vec<String> = input
        .drop_headers
        .clone()
        .unwrap_or_default()
        .iter()
        .map(|s| s.to_lowercase())
        .collect();
    let overrides: HashMap<String, String> = input
        .header_overrides
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|HeaderPair { name, value }| (name.to_lowercase(), value))
        .collect();

    let mut builder = client.request(http_method, &input.target_url);
    for (name, value) in original.headers.as_object().into_iter().flatten() {
        let lower = name.to_lowercase();
        if name.starts_with("__") || lower == "content-type" {
            continue;
        }
        if HOP_BY_HOP.contains(&lower.as_str())
            || NEVER_FORWARD.contains(&lower.as_str())
            || drop_headers.contains(&lower)
        {
            continue;
        }
        let value = overrides.get(&lower).cloned().unwrap_or_else(|| {
            value.as_str().unwrap_or_default().to_string()
        });
        builder = builder.header(name, value);
    }
    // Content-Type: from overrides, else from the original capture.
    if let Some(ct) = overrides.get("content-type") {
        builder = builder.header("content-type", ct);
    } else if let Some(ct) = &original.content_type {
        if !ct.is_empty() && !drop_headers.contains(&"content-type".to_string()) {
            builder = builder.header("content-type", ct);
        }
    }
    for HeaderPair { name, value } in input.header_overrides.clone().unwrap_or_default() {
        builder = builder.header(name, value);
    }

    let body = input
        .body_override
        .clone()
        .or_else(|| original.body_text.clone())
        .filter(|_| !matches!(method.as_str(), "GET" | "HEAD"));
    if let Some(b) = body {
        builder = builder.body(b);
    }

    let start = Instant::now();
    let response = builder.send().await.map_err(|e| format!("transport error: {e}"))?;
    let status = response.status().as_u16();
    let mut response_headers = serde_json::Map::new();
    for (name, value) in response.headers().iter() {
        let v = value.to_str().unwrap_or("").to_string();
        response_headers
            .entry(name.as_str().to_string())
            .and_modify(|existing: &mut serde_json::Value| {
                if let Some(arr) = existing.as_array_mut() {
                    arr.push(serde_json::Value::String(v.clone()));
                }
            })
            .or_insert_with(|| serde_json::Value::Array(vec![serde_json::Value::String(v)]));
    }
    // Flatten single-value header arrays for the client shape.
    let flat: serde_json::Map<String, serde_json::Value> = response_headers
        .into_iter()
        .map(|(k, v)| {
            let s = v
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .unwrap_or_default();
            (k, serde_json::Value::String(s))
        })
        .collect();

    let bytes = response.bytes().await.unwrap_or_default();
    let preview: String = {
        let slice: &[u8] = &bytes[..bytes.len().min(8 * 1024)];
        String::from_utf8_lossy(slice).to_string()
    };
    let duration_ms = start.elapsed().as_millis() as u64;

    Ok(crate::models::ReplayResult {
        request_id: String::new(), // filled by the route after storing the row
        target_url: input.target_url.clone(),
        status,
        duration_ms,
        response_headers: serde_json::Value::Object(flat),
        response_body_preview: preview,
        error: None,
    })
}
