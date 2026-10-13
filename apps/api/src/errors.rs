use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldIssue {
    pub field: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiErrorBody {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Vec<FieldIssue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_after_secs: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_bytes: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvelopeMeta {
    pub request_id: String,
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

/// Unified response envelope — every JSON API response uses this.
#[derive(Debug, Serialize)]
pub struct ApiResponseEnvelope<T: Serialize> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<ApiErrorBody>,
    pub meta: EnvelopeMeta,
}

pub fn new_meta() -> EnvelopeMeta {
    EnvelopeMeta {
        request_id: uuid::Uuid::new_v4().to_string(),
        timestamp: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        cursor: None,
        total: None,
    }
}

pub fn ok<T: Serialize>(data: T) -> Envelope<T> {
    Envelope {
        status: StatusCode::OK,
        body: ApiResponseEnvelope {
            success: true,
            data: Some(data),
            error: None,
            meta: new_meta(),
        },
    }
}

pub fn created<T: Serialize>(data: T) -> Envelope<T> {
    Envelope {
        status: StatusCode::CREATED,
        body: ApiResponseEnvelope {
            success: true,
            data: Some(data),
            error: None,
            meta: new_meta(),
        },
    }
}

pub struct Envelope<T: Serialize> {
    pub status: StatusCode,
    pub body: ApiResponseEnvelope<T>,
}

impl<T: Serialize> IntoResponse for Envelope<T> {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}

/// Application error enum mapped to the envelope with correct HTTP status.
#[derive(Debug)]
pub enum AppError {
    NotFound { message: String },
    Unauthorized { message: String },
    Validation { message: String, details: Vec<FieldIssue> },
    RateLimited { retry_after_secs: u64 },
    PayloadTooLarge { limit_bytes: i64 },
    Gone { message: String },
    Internal { message: String },
}

impl AppError {
    pub fn validation(message: impl Into<String>) -> Self {
        AppError::Validation { message: message.into(), details: Vec::new() }
    }
    pub fn not_found(message: impl Into<String>) -> Self {
        AppError::NotFound { message: message.into() }
    }
    pub fn unauthorized(message: impl Into<String>) -> Self {
        AppError::Unauthorized { message: message.into() }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, message, details, retry_after, limit_bytes): (
            StatusCode,
            &'static str,
            String,
            Option<Vec<FieldIssue>>,
            Option<u64>,
            Option<i64>,
        ) = match &self {
            AppError::NotFound { message } => (StatusCode::NOT_FOUND, "not_found", message.clone(), None, None, None),
            AppError::Unauthorized { message } => {
                (StatusCode::UNAUTHORIZED, "unauthorized", message.clone(), None, None, None)
            }
            AppError::Validation { message, details } => {
                (StatusCode::BAD_REQUEST, "validation", message.clone(), Some(details.clone()), None, None)
            }
            AppError::RateLimited { retry_after_secs } => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "rate limit exceeded".to_string(),
                None,
                Some(*retry_after_secs),
                None,
            ),
            AppError::PayloadTooLarge { limit_bytes } => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                "payload exceeds allowed size".to_string(),
                None,
                None,
                Some(*limit_bytes),
            ),
            AppError::Gone { message } => (StatusCode::GONE, "gone", message.clone(), None, None, None),
            AppError::Internal { message } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal", message.clone(), None, None, None)
            }
        };

        let mut resp = (
            status,
            Json(ApiResponseEnvelope::<serde_json::Value> {
                success: false,
                data: None,
                error: Some(ApiErrorBody { code, message, details, retry_after_secs: retry_after, limit_bytes }),
                meta: new_meta(),
            }),
        )
            .into_response();
        if let Some(secs) = retry_after {
            if let Ok(v) = axum::http::HeaderValue::from_str(&secs.to_string()) {
                resp.headers_mut().insert(axum::http::header::RETRY_AFTER, v);
            }
        }
        resp
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        tracing::error!(error = %e, "database error");
        AppError::Internal { message: "internal storage error".to_string() }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::NotFound { message } => write!(f, "not_found: {message}"),
            AppError::Unauthorized { message } => write!(f, "unauthorized: {message}"),
            AppError::Validation { message, .. } => write!(f, "validation: {message}"),
            AppError::RateLimited { .. } => write!(f, "rate_limited"),
            AppError::PayloadTooLarge { .. } => write!(f, "payload_too_large"),
            AppError::Gone { message } => write!(f, "gone: {message}"),
            AppError::Internal { message } => write!(f, "internal: {message}"),
        }
    }
}
