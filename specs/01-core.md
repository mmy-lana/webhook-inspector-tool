## Core Domain, Schema, and Contracts

### 1. Database — LibSQL/SQLite DDL (executed idempotently at boot)

```sql
CREATE TABLE IF NOT EXISTS bins (
  id            TEXT PRIMARY KEY,                -- uuid v4
  slug          TEXT NOT NULL UNIQUE,            -- random 12-16 char base62 prefix (+ optional custom suffix)
  name          TEXT,                            -- optional human label
  created_at    TEXT NOT NULL,                   -- RFC 3339 UTC
  expires_at    TEXT,                            -- nullable TTL; NULL = default policy window applies
  ttl_seconds   INTEGER NOT NULL DEFAULT 86400,  -- 24h default
  max_requests  INTEGER NOT NULL DEFAULT 500,    -- retention cap per bin
  request_count INTEGER NOT NULL DEFAULT 0,      -- denormalized, maintained in txn with inserts
  is_locked     INTEGER NOT NULL DEFAULT 0,      -- 1 = reject further captures (410 Gone)
  last_activity_at TEXT
);

CREATE TABLE IF NOT EXISTS requests (
  id            TEXT PRIMARY KEY,                -- uuid v4
  bin_id        TEXT NOT NULL REFERENCES bins(id) ON DELETE CASCADE,
  method        TEXT NOT NULL,                   -- HTTP method as received, uppercased
  path          TEXT NOT NULL,                   -- path under /hook/:slug, leading '/', '/' if root
  query         TEXT NOT NULL DEFAULT '{}',      -- JSON object: { key: [values...] }
  headers       TEXT NOT NULL DEFAULT '{}',      -- JSON object preserving order; duplicate names comma-joined
  body          BLOB,                            -- raw bytes; NULL only if request had no body
  body_encoding TEXT NOT NULL DEFAULT 'utf8' CHECK (body_encoding IN ('utf8','base64','none')),
  content_type  TEXT,                            -- trimmed Content-Type, NULL if absent
  body_truncated INTEGER NOT NULL DEFAULT 0,     -- 1 = size limit hit; body holds truncated bytes
  declared_size INTEGER,                         -- Content-Length as claimed by sender, if any
  size_bytes    INTEGER NOT NULL DEFAULT 0,      -- actual stored body byte length
  source_ip     TEXT,                            -- resolved client IP (proxy-aware)
  user_agent    TEXT,
  received_at   TEXT NOT NULL,                   -- RFC 3339 UTC, indexed for cursoring
  seq           INTEGER NOT NULL,                -- per-bin monotonically increasing sequence
  replay_of     TEXT REFERENCES requests(id) ON DELETE SET NULL,  -- set when this row was created by replay
  created_at    TEXT NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_requests_bin_seq
  ON requests (bin_id, seq);
CREATE INDEX IF NOT EXISTS idx_requests_bin_received
  ON requests (bin_id, received_at DESC);
CREATE INDEX IF NOT EXISTS idx_requests_method
  ON requests (bin_id, method);
CREATE INDEX IF NOT EXISTS idx_requests_replay_of
  ON requests (replay_of) WHERE replay_of IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_bins_expires
  ON bins (expires_at) WHERE expires_at IS NOT NULL;

CREATE TABLE IF NOT EXISTS _migrations (
  id          INTEGER PRIMARY KEY,
  name        TEXT NOT NULL UNIQUE,
  applied_at  TEXT NOT NULL
);
```

PRAGMAs at open: `journal_mode=WAL`, `synchronous=NORMAL`, `foreign_keys=ON`, `busy_timeout=5000`.

### 2. Rust Structs (Serde)

```rust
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturedRequest {
    pub id: String,
    pub bin_id: String,
    pub method: String,
    pub path: String,
    pub query: serde_json::Value,          // { key: [values] }
    pub headers: serde_json::Value,        // ordered object
    pub body_encoding: BodyEncoding,       // Utf8 | Base64 | None
    pub content_type: Option<String>,
    pub body_truncated: bool,
    pub declared_size: Option<i64>,
    pub size_bytes: i64,
    pub source_ip: Option<String>,
    pub user_agent: Option<String>,
    pub received_at: String,
    pub seq: i64,
    pub replay_of: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum BodyEncoding { Utf8, Base64, None }

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestSummary {              // SSE + list rows; omits body
    pub id: String, pub bin_id: String, pub method: String, pub path: String,
    pub content_type: Option<String>, pub size_bytes: i64, pub body_truncated: bool,
    pub source_ip: Option<String>, pub received_at: String, pub seq: i64,
    pub replay_of: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBinRequest { pub name: Option<String>, pub ttl_seconds: Option<i64>, pub max_requests: Option<i64>, pub custom_suffix: Option<String> }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayRequest {
    pub target_url: String,
    pub method: Option<String>,          // default: original method
    pub header_overrides: Option<Vec<HeaderPair>>,  // { name, value }
    pub drop_headers: Option<Vec<String>>,          // case-insensitive names to strip
    pub body_override: Option<String>,   // if present, replaces original body (utf8 only)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayResult {
    pub request_id: String,              // id of the replayed capture row stored in the bin
    pub target_url: String,
    pub status: u16,
    pub duration_ms: u64,
    pub response_headers: serde_json::Value,
    pub response_body_preview: String,   // first 8 KiB, lossy utf8
    pub error: Option<String>,           // transport-level failure
}

#[derive(Debug, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum AppError {
    NotFound { message: String },
    Validation { message: String, details: Vec<FieldIssue> },
    RateLimited { retry_after_secs: u64 },
    PayloadTooLarge { limit_bytes: i64 },
    Gone { message: String },            // locked/expired bin capture
    Internal { message: String },
}
```

### 3. Retention Policy

- **Max requests per bin:** enforced transactionally on insert — if `request_count >= max_requests`, the oldest rows by `seq` are deleted in the same transaction until one slot is free; `request_count` is incremented/decremented in the same txn.
- **TTL cleanup task:** a `tokio::spawn`ed interval task runs every 5 minutes: deletes bins where `expires_at < now()` **or** `last_activity_at + ttl_seconds < now()` (cascades to requests); then deletes any orphan request rows older than the global hard cap (7 days) regardless of bin state. Each pass logs the count removed. Bin deletion emits a `bin-expired` SSE event before removal (best-effort, in-process).
- Global hard caps: 10 MiB body, 50 MiB per bin, 5000 rows per bin absolute maximum regardless of user config.

### 4. Seed Requirements

On first boot (empty `bins` table) the backend optionally seeds, when `SEED_DEMO=true`: one bin `demo-inspector-<rand4>` with 3 pre-captured requests — a JSON POST webhook, a form-encoded POST, and a GET with query params — so a fresh clone shows a populated feed. Seeding never runs in production mode (`NODE_ENV`/`APP_ENV=production`).

### 5. TypeScript DTOs (packages/shared — source of truth for FE)

```ts
export type BodyEncoding = 'utf8' | 'base64' | 'none';

export interface ApiResponseEnvelope<T> {
  success: boolean;
  data: T | null;
  error: ApiError | null;
  meta: { requestId: string; timestamp: string; cursor?: string; total?: number };
}

export interface ApiError { code: ErrorCode; message: string; details?: FieldIssue[]; retryAfterSecs?: number; limitBytes?: number }
export type ErrorCode = 'not_found' | 'validation' | 'rate_limited' | 'payload_too_large' | 'gone' | 'internal';
export interface FieldIssue { field: string; message: string }

export interface Bin {
  id: string; slug: string; name: string | null; createdAt: string; expiresAt: string | null;
  ttlSeconds: number; maxRequests: number; requestCount: number; isLocked: boolean; lastActivityAt: string | null;
}

export interface RequestSummary {
  id: string; binId: string; method: string; path: string; contentType: string | null;
  sizeBytes: number; bodyTruncated: boolean; sourceIp: string | null; receivedAt: string;
  seq: number; replayOf: string | null;
}

export interface CapturedRequest extends RequestSummary {
  query: Record<string, string[]>;
  headers: Record<string, string>;
  bodyEncoding: BodyEncoding;
  bodyText: string | null;            // utf8 bodies: raw text
  bodyBase64: string | null;          // binary bodies: base64
  parsedJson: unknown | null;         // non-null iff content-type json-ish AND utf8 parse succeeds
  parsedForm: Record<string, string[]> | null;
}

export interface CreateBinInput { name?: string; ttlSeconds?: number; maxRequests?: number; customSuffix?: string }
export interface ReplayInput {
  targetUrl: string; method?: string;
  headerOverrides?: { name: string; value: string }[];
  dropHeaders?: string[]; bodyOverride?: string;
}
export interface ReplayResult {
  requestId: string; targetUrl: string; status: number; durationMs: number;
  responseHeaders: Record<string, string>; responseBodyPreview: string; error: string | null;
}

export type SseEvent =
  | { type: 'capture'; binId: string; request: RequestSummary }
  | { type: 'bin-cleared'; binId: string }
  | { type: 'bin-expired'; binId: string }
  | { type: 'ping' };

export type HttpErrorCode = typeof ErrorCode; // mirror of AppError codes
```

### 6. Status Enumerations

- **HTTP statuses used by the API:** 200 (read/success), 201 (bin created), 204 (delete), 400 validation, 404 unknown slug/request, 410 gone (locked/expired bin capture), 413 payload too large, 429 rate limited, 500 internal.
- **BodyEncoding:** `utf8` | `base64` | `none`.
- **ErrorCode:** `not_found` | `validation` | `rate_limited` | `payload_too_large` | `gone` | `internal`.
- **SSE event types:** `capture` | `bin-cleared` | `bin-expired` | `ping`.
- **Capture disposition:** `stored` | `stored-truncated` | `rejected-rate-limited` | `rejected-gone`.

---
