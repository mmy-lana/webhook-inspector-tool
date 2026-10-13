use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bin {
    pub id: String,
    pub slug: String,
    pub name: Option<String>,
    pub created_at: String,
    pub expires_at: Option<String>,
    pub ttl_seconds: i64,
    pub max_requests: i64,
    pub request_count: i64,
    pub is_locked: bool,
    pub last_activity_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_url: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BodyEncoding {
    Utf8,
    Base64,
    None,
}

impl BodyEncoding {
    pub fn as_str(&self) -> &'static str {
        match self {
            BodyEncoding::Utf8 => "utf8",
            BodyEncoding::Base64 => "base64",
            BodyEncoding::None => "none",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestSummary {
    pub id: String,
    pub bin_id: String,
    pub method: String,
    pub path: String,
    pub content_type: Option<String>,
    pub size_bytes: i64,
    pub body_truncated: bool,
    pub source_ip: Option<String>,
    pub received_at: String,
    pub seq: i64,
    pub replay_of: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedRequest {
    // summary fields
    pub id: String,
    pub bin_id: String,
    pub method: String,
    pub path: String,
    pub content_type: Option<String>,
    pub size_bytes: i64,
    pub body_truncated: bool,
    pub source_ip: Option<String>,
    pub received_at: String,
    pub seq: i64,
    pub replay_of: Option<String>,
    // detail fields
    pub query: serde_json::Value,
    pub headers: serde_json::Value,
    pub body_encoding: BodyEncoding,
    pub body_text: Option<String>,
    pub body_base64: Option<String>,
    pub parsed_json: serde_json::Value,
    pub parsed_form: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBinInput {
    pub name: Option<String>,
    pub ttl_seconds: Option<i64>,
    pub max_requests: Option<i64>,
    pub custom_suffix: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PatchBinInput {
    pub name: Option<String>,
    pub is_locked: Option<bool>,
    pub ttl_seconds: Option<i64>,
    pub max_requests: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderPair {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayInput {
    pub target_url: String,
    pub method: Option<String>,
    pub header_overrides: Option<Vec<HeaderPair>>,
    pub drop_headers: Option<Vec<String>>,
    pub body_override: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayResult {
    pub request_id: String,
    pub target_url: String,
    pub status: u16,
    pub duration_ms: u64,
    pub response_headers: serde_json::Value,
    pub response_body_preview: String,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ClearResult {
    pub deleted: u64,
}

#[derive(Debug, Serialize)]
pub struct CurlExport {
    pub command: String,
}

#[derive(Debug, Serialize)]
pub struct HealthStatus {
    pub ok: bool,
    pub db: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SseEvent {
    Capture {
        bin_id: String,
        request: RequestSummary,
    },
    BinCleared {
        bin_id: String,
    },
    BinExpired {
        bin_id: String,
    },
    Ping,
}
