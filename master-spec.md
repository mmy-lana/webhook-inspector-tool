# webhook-inspector-tool — Master Specification

Project 12 of 14 · Real-Time Webhook Inspector
Stack: Svelte 5 (runes) + Rust (Axum + Serde) + Turso (embedded LibSQL/SQLite)
Ports: FE 5112 · BE 8112 · DB: embedded SQLite file (no external DB port)
Theme: Developer DevTools dark console aesthetic

---

##### ARCHITECTURE.md

## Real-Time Webhook Inspector — Architecture

### 1. Purpose

A developer tool for inspecting webhooks in real time. A user creates a short-lived "bin" (an unguessable endpoint URL), points third-party services at it, and watches every incoming HTTP request appear live via SSE. Each capture can be inspected (method, path, query, headers, parsed JSON payload, raw body, timing, source IP), replayed to a configured target URL, and exported as `curl`.

### 2. Turborepo Monorepo Topology

```
webhook-inspector-tool/
├── turbo.json                     # task graph: build, dev, lint, test pipelines
├── package.json                   # pnpm workspaces root, turbo runner
├── pnpm-workspace.yaml
├── .env.example                   # DATABASE_URL=file:local.db, BE/FE ports
├── frontend/                      # Svelte 5 SPA (runes) — Vite dev server
│   ├── package.json
│   ├── vite.config.ts             # port 5112, proxy /api and /sse → 127.0.0.1:8112
│   ├── tailwind.config + app.css  # Tailwind v4 @theme tokens (see specs/02)
│   └── src/
│       ├── routes/                # SvelteKit-free SPA router or file routes
│       ├── lib/
│       │   ├── components/        # atoms → molecules (RequestRow, HeaderTable, PayloadViewer…)
│       │   ├── stores/            # runes-based state: $state, $derived, $effect
│       │   ├── api/               # typed fetch client over ApiResponseEnvelope<T>
│       │   └── sse/               # EventSource reconnect + backoff layer
│       └── app.html
├── backend/                       # Rust — Axum + Serde + Tokio
│   ├── Cargo.toml                 # axum = "latest", serde = "latest", tokio full features
│   └── src/
│       ├── main.rs                # router assembly, listener on 0.0.0.0:8112
│       ├── routes/
│       │   ├── api/               # /api/* JSON API (bins, requests, replay, admin)
│       │   ├── capture.rs         # catch-all /hook/:slug/*capture route
│       │   └── events.rs          # SSE stream /api/events/:slug
│       ├── db/                    # Turso/LibSQL client, migrations, retention task
│       ├── models/                # serde structs shared with TS DTOs
│       ├── services/              # capture, replay, retention, slug generation
│       └── state.rs               # AppState { db, broadcast hub, config }
├── packages/
│   └── shared/                    # DTOs + zod-like TS validation + status enums
│       ├── package.json           # consumed by frontend/; mirrored by backend serde
│       └── src/index.ts
├── docker/
│   ├── Dockerfile.backend         # multi-stage: cargo chef build → distroless/debian-slim runtime
│   ├── Dockerfile.frontend        # multi-stage: node build → nginx static serving on 5112
│   ├── nginx.conf                 # SPA fallback; /api + /sse proxy → backend:8112
│   └── compose.yaml               # two services, embedded SQLite volume
└── .turbo/                        # build cache (gitignored)
```

**Task graph (turbo.json):** `build` depends on `^build`; `packages/shared` builds first; `frontend#build` depends on `shared#build`; `backend#build` invokes `cargo build --release` via a package-script shim so Turbo caches it; `test` and `lint` are leaf tasks with `persistent: false`.

### 3. Assigned Ports

| Concern | Binding | Notes |
|---|---|---|
| Frontend SPA | `http://localhost:5112` | Vite dev server in dev; nginx in container |
| Backend API | `http://localhost:8112` | Axum listener `0.0.0.0:8112` |
| Database | none (no external DB port) | Embedded LibSQL/SQLite file `data/webhook-inspector.db` opened by the backend process itself; Turso client in **embedded replica / local-file mode** (`libsql://` file URL or `sqlite:data/...`). There is deliberately no database service in compose.yaml and no DB port to secure. |

In dev, Vite proxies `/api/*` and `/sse/*` (SSE must not be buffered: proxy configured with `changeOrigin`, no response buffering) to `127.0.0.1:8112`. In production, nginx performs the same proxying so the browser only ever talks to port 5112.

### 4. Toolchain

- **Node/pnpm:** latest Node LTS, latest pnpm, latest Turborepo. Enforced via `packageManager` field and an engines check.
- **Rust:** latest stable toolchain (`rustup update stable`), `cargo` for build/test/clippy/fmt. Dependencies declared as `axum = "latest"`, `serde = "latest"`, `serde_json = "latest"`, `tokio = { version = "latest", features = ["full"] }`, `tower = "latest"`, `tower-http = "latest"` (features: `cors`, `trace`, `limit`), `libsql = "latest"`, `uuid = "latest"`, `rand = "latest"`, `tracing = "latest"`, `tracing-subscriber = "latest"`.
- **CORS:** `tower_http::cors::CorsLayer` is constructed **explicitly** allowing origin `http://localhost:5112` (plus `http://127.0.0.1:5112`), methods `GET, POST, PUT, PATCH, DELETE, OPTIONS`, headers `content-type, authorization, x-requested-with`, and `allow_credentials(false)`. SSE endpoints get the same layer; `OPTIONS` preflights short-circuit at the layer.
- **DB:** embedded LibSQL (SQLite-compatible) file; migrations run at backend boot inside a startup task, idempotent (`CREATE TABLE IF NOT EXISTS`), recorded in a `_migrations` table.

### 5. Global Data Layer — Capture Pipeline

1. **Catch-all capture:** Axum fallback-style route `/hook/:slug` and `/hook/:slug/*rest` accept **any** method (axum `any()`). The handler reads method, full path suffix, raw query string, all headers (preserved in original order, duplicated header names joined with `, `), content-type, client IP (from `ConnectInfo` behind a trusted-proxy-aware resolver), and the **raw body bytes**.
2. **Serde persistence:** the request is serialized into typed Serde structs; `headers` are stored as a JSON object, `query` as a JSON object of arrays, `body` stored as `BLOB` when non-UTF-8 and `TEXT` when valid UTF-8 (a `body_encoding` column records which). Parsing to pretty/structured JSON for display happens at read time — the raw bytes are the source of truth.
3. **Insert & broadcast:** the row is inserted into SQLite (WAL mode, `busy_timeout` set), then an in-process `tokio::sync::broadcast` hub keyed by slug publishes a lightweight `CaptureEvent` to all SSE subscribers for that bin. SSE payload contains the new request summary (not the full body) to keep frames small; clients fetch full detail lazily.
4. **SSE live updates:** `GET /api/events/:slug` streams `text/event-stream` with events `capture` (new request), `bin-cleared`, `bin-expired`, `ping` (30s keepalive). Client uses `EventSource` with exponential backoff reconnect; missed events are healed on reconnect by comparing the last seen `received_at`/id cursor and refetching `/api/bins/:slug/requests?after=<cursor>`.
5. **Unified envelope:** every JSON API response (except raw capture and SSE) uses:

```ts
ApiResponseEnvelope<T> = {
  success: boolean;
  data: T | null;
  error: ApiError | null;        // { code, message, details? }
  meta: { requestId: string; timestamp: string; cursor?: string; total?: number };
}
```

The backend has a `Serialize`/`Deserialize` generic `ApiResponseEnvelope<T>` in `models/`; a helper `IntoResponse` impl maps `AppError` variants to the envelope with correct HTTP status. The frontend api client unwraps the envelope once and throws typed errors on `success: false`.

### 6. Security

- **Unguessable slugs:** bin slugs are generated from a 128-bit CSPRNG (`rand::rngs::OsRng`) encoded as base58/base62, 12–16 chars (e.g. `https://host/hook/k7Rm2Xq9TpvB4a`). Enumeration is infeasible; slugs are not sequential and not derived from user input. Optional custom slug suffix is user-entered but constrained to `[a-z0-9-]{3,32}` and still requires the random prefix to remain unguessable.
- **Rate limiting:** `tower` middleware (in-memory token bucket per client IP, keyed via `x-forwarded-for` first entry when behind the trusted proxy) applied to capture routes and to the bin-creation API. Defaults: bin creation 10/min/IP; capture 120/min/IP per bin with a global per-IP ceiling; 429 responses use the standard envelope with `code: "rate_limited"` and `Retry-After`.
- **Body size limits:** `tower_http::limit::RequestBodyLimitLayer` — 2 MiB default per captured request (configurable via env, hard cap 10 MiB). Oversized bodies are stored as truncated stubs with `truncated: true` and a `size_declared` estimate; the connection is not aborted mid-read (we drain up to the limit so webhooks get a real 200/413). Bin-creation and replay payloads capped at 64 KiB.
- **Error boundaries:** backend — `AppError` enum with `IntoResponse` mapping every failure to the envelope; `tracing` structured logs with `requestId`; panics caught by a catch-upw `CatchPanicLayer` returning 500 envelope. Frontend — Svelte error boundaries around the live feed and inspector panes; SSE failures degrade to polling with an explicit "connection lost, retrying" banner.
- **Replay safety:** replay target URL must be `http(s)`; the backend optionally blocks private/loopback CIDRs (SSRF guard) via config; replay never forwards `Host`, `Cookie`, or hop-by-hop headers from the original capture.
- **Retention:** automatic cleanup (below) prevents unbounded disk growth; bin TTL default 24 h with configurable max.

### 7. Cross-Cutting Decisions

- Single process, single SQLite file: no distributed state; broadcast hub is in-memory (single-replica deployment assumption documented).
- All timestamps stored as RFC 3339 strings (UTC) plus a monotonically increasing integer `id` for stable ordering/cursoring.
- `packages/shared` is the contract source of truth for TypeScript; the Rust side mirrors the same shapes with serde `rename_all = "camelCase"` and is covered by contract tests asserting JSON parity.
- Observability: `tower-http::trace::TraceLayer`, `tracing-subscriber` env-filtered JSON logs; `/api/health` liveness + readiness endpoint.

---

##### TASKS.md

## Task Checklist

- [ ] **Task 1 — Environment baseline, shared contracts, and DB init**
  - [ ] Scaffold Turborepo workspace (`frontend/`, `backend/`, `packages/shared/`, `docker/`)
  - [ ] Pin toolchain via `packageManager` + engines: latest Node/pnpm/Turbo, Rust stable latest
  - [ ] Define `packages/shared` DTOs and status enums (see specs/01) with validation helpers
  - [ ] Backend: Axum skeleton on 8112, Serde models, `ApiResponseEnvelope<T>`, health endpoint
  - [ ] Turso/LibSQL embedded file mode; migration runner + full DDL from specs/01
  - [ ] tower-http CorsLayer explicitly allowing `http://localhost:5112`; trace + body-limit layers
  - [ ] Vite dev server on 5112 with `/api` + `/sse` proxy; smoke test create-bin → capture round trip
- [ ] **Task 2 — Design system primitives & atomic UI**
  - [ ] Tailwind v4 `@theme` DevTools dark console tokens (palette, mono font, syntax colors)
  - [ ] Atoms: Button, CopyButton, Badge, Spinner, Tooltip, IconButton (≥44×44px touch targets)
  - [ ] Molecules: RequestRow, HeaderTable, PayloadViewer with JSON syntax highlighting, StatusPill, EmptyState, Toast
  - [ ] Split-pane layout shell with mobile-first stacked behavior at 360/390/430/768/1024+
  - [ ] Component tests + visual smoke checklist per specs/02
- [ ] **Task 3 — Feature Module 1: Endpoint tunnel & capture (end-to-end)**
  - [ ] Bin creation API + slug generation (CSPRNG base62) + bin detail API
  - [ ] Catch-all capture route `/hook/:slug/*` for any method; header/query/body capture via Serde
  - [ ] Binary vs UTF-8 body handling, chunked encoding, size/truncation rules
  - [ ] SSE broadcast hub + `/api/events/:slug` stream with keepalive & cursor heal
  - [ ] Frontend live feed: auto-scrolling request list, connection-status banner, copy-URL affordance
- [ ] **Task 4 — Feature Module 2: Request inspector & replay (end-to-end)**
  - [ ] Request detail API (full headers, parsed payload variants, raw body, hex preview)
  - [ ] PayloadViewer: pretty JSON with syntax highlighting, raw view, headers/form/binary tabs
  - [ ] Replay-to-target: configure target URL/method/headers, execute, show replay result diff
  - [ ] curl export shape + CopyButton integration; per-request delete; bin filter/search
  - [ ] Retention admin: per-bin max requests, TTL display, manual "clear bin"
- [ ] **Task 5 — Routing shell, state, and responsive verification**
  - [ ] SPA routes: Home/Bin list, Bin workspace (feed + inspector), 404, deep-link to request
  - [ ] Runes-based stores: bins, live feed, selection, filters, SSE connection state
  - [ ] Responsive verification matrix 360/390/430/768/1024+ (split-pane → stacked)
  - [ ] Error boundaries, empty/loading states, keyboard navigation, a11y pass
- [ ] **Task 6 — Production docker orchestration & build verification**
  - [ ] Multi-stage `Dockerfile.backend` (cargo build → slim runtime) and `Dockerfile.frontend` (node build → nginx)
  - [ ] nginx.conf: SPA fallback, `/api` + unbuffered `/sse` proxy to backend:8112
  - [ ] compose.yaml: two services + named volume for SQLite file; no external DB port
  - [ ] `turbo build` full green build; end-to-end smoke against compose stack on 5112
  - [ ] Docs: README run instructions, env reference, retention/limits table

---

##### specs/01-core.md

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

##### specs/02-ui-primitives.md

## Design System — DevTools Dark Console

### 1. Design Tokens

| Token | Value | Use |
|---|---|---|
| `--bg-base` | `#1e1e1e` | app background (Chrome DevTools dark) |
| `--bg-panel` | `#252526` | panels/toolbars |
| `--bg-elevated` | `#2d2d2d` | dropdowns, modals, hover rows |
| `--bg-input` | `#3c3c3c` | inputs, code fields |
| `--border-subtle` | `#3c3c3c` | 1px panel borders |
| `--border-strong` | `#505050` | focus/dividers |
| `--text-primary` | `#d4d4d4` | body text |
| `--text-secondary` | `#9d9d9d` | labels, muted |
| `--text-faint` | `#6e6e6e` | timestamps, disabled |
| `--accent-blue` | `#569cd6` | links, selection, primary actions |
| `--method-get` | `#6a9955` | GET pill |
| `--method-post` | `#dcdcaa` | POST pill |
| `--method-put` | `#569cd6` | PUT pill |
| `--method-delete` | `#f48771` | DELETE pill |
| `--method-patch` | `#c586c0` | PATCH pill |
| `--status-2xx` | `#6a9955` | success |
| `--status-3xx` | `#569cd6` | redirect |
| `--status-4xx` | `#dcdcaa` | client error |
| `--status-5xx` | `#f48771` | server error |
| `--syntax-key` | `#9cdcfe` | JSON property names |
| `--syntax-string` | `#ce9178` | JSON strings |
| `--syntax-number` | `#b5cea8` | numbers |
| `--syntax-boolean` | `#569cd6` | true/false/null |
| `--syntax-punct` | `#d4d4d4` | braces, commas |
| `--syntax-null` | `#569cd6` | null |
| `--error` | `#f48771` | destructive, connection lost |
| `--warning` | `#dcdcaa` | truncation, rate-limit banners |
| `--success` | `#6a9955` | copied confirmation |
| `--font-mono` | `"JetBrains Mono", "SF Mono", Menlo, Consolas, monospace` | all data surfaces |
| `--font-ui` | `system-ui, -apple-system, sans-serif` | only marketing/empty-state copy |

Base rules: dark theme only; mono font everywhere data appears; density compact (row height 32px desktop, 44px touch rows on mobile); focus ring 2px `--accent-blue` with 2px offset; scrollbar styled thin dark like DevTools.

### 2. Tailwind v4 `@theme` Mapping

```css
@import "tailwindcss";

@theme {
  --color-base: #1e1e1e;
  --color-panel: #252526;
  --color-elevated: #2d2d2d;
  --color-input: #3c3c3c;
  --color-border-subtle: #3c3c3c;
  --color-border-strong: #505050;
  --color-text: #d4d4d4;
  --color-text-muted: #9d9d9d;
  --color-text-faint: #6e6e6e;
  --color-accent: #569cd6;
  --color-ok: #6a9955;
  --color-warn: #dcdcaa;
  --color-err: #f48771;
  --color-method-get: #6a9955;
  --color-method-post: #dcdcaa;
  --color-method-put: #569cd6;
  --color-method-delete: #f48771;
  --color-method-patch: #c586c0;
  --color-syn-key: #9cdcfe;
  --color-syn-string: #ce9178;
  --color-syn-number: #b5cea8;
  --color-syn-boolean: #569cd6;

  --font-mono: "JetBrains Mono", "SF Mono", Menlo, Consolas, monospace;
  --font-ui: system-ui, -apple-system, sans-serif;

  --text-code: 0.8125rem;      /* 13px, line-height 1.5 */
  --text-row: 0.8125rem;

  --spacing-touch: 44px;       /* minimum touch target */

  --radius-panel: 6px;
}
```

### 3. Mobile-First Responsive Behavior

| Breakpoint | Layout |
|---|---|
| **360px** | Single column. Top: bin URL card with copy button. Below: stacked request list (full-width rows, 44px min height). Selecting a request pushes the inspector as a full-screen sheet with a back affordance. Filters collapse into a "Filter" disclosure. |
| **390px** | Same as 360; bin URL card shows the slug truncated with ellipsis and a copy icon instead of the full URL. |
| **430px** | Same stacked model; request rows gain inline method pill + relative time on one line, path on second line. |
| **768px** | Two-pane side-by-side appears: left 45% list, right 55% inspector, vertically split by a draggable divider (min pane width 320px, drag disabled below 768). Inspector tabs (Headers / Payload / Raw) become a horizontal tab bar. |
| **1024px+** | Full DevTools console: optional third column (bin settings/telemetry) toggled from the toolbar; list shows extra columns (size, content-type); persistent filter bar; max content width 1600px centered. |

Touch: all interactive elements ≥ 44×44px (rows, tabs, icon buttons use padding to expand hit area); `touch-action: manipulation`; horizontal swipe on a request row (≥768 only) reveals delete; no hover-only affordances on touch (copy buttons always visible on ≤768).

### 4. Atomic Component Signatures (Svelte 5, runes; props via `$props()`)

```ts
// Button — variants: primary | ghost | danger; size: sm | md | touch
{ text: string; onClick: () => void; variant?: 'primary'|'ghost'|'danger'; size?: 'sm'|'md'|'touch'; disabled?: boolean; type?: 'button'|'submit'; ariaLabel?: string }

// IconButton — always ≥44×44 hit area
{ icon: 'copy'|'trash'|'refresh'|'close'|'play'|'filter'|'settings'; onClick: () => void; ariaLabel: string; disabled?: boolean; active?: boolean }

// CopyButton — copies text, transient "Copied" state (success color, 1.5s)
{ value: string; label?: string; compact?: boolean; onCopied?: () => void }

// Badge — generic pill
{ text: string; color?: 'neutral'|'ok'|'warn'|'err'|'accent'; mono?: boolean }

// MethodPill — fixed-width method tag colored per --method-*
{ method: string }

// StatusPill — HTTP status colored per 2xx/3xx/4xx/5xx
{ status: number | null }   // null = transport error → shows "ERR"

// RequestRow — one captured request in the live feed
{ request: RequestSummary; selected: boolean; onSelect: (id: string) => void; onDelete?: (id: string) => void; showMeta?: boolean }

// HeaderTable — request headers, sticky first column, search filter box
{ headers: Record<string, string>; filterable?: boolean; maxHeight?: string }

// PayloadViewer — tabbed body view with JSON syntax highlighting
{
  bodyText: string | null;
  bodyBase64: string | null;
  encoding: BodyEncoding;
  contentType: string | null;
  parsedJson: unknown | null;
  parsedForm: Record<string, string[]> | null;
  truncated: boolean;
  sizeBytes: number;
  defaultTab?: 'pretty' | 'raw' | 'preview';
}

// JsonView — recursive syntax-highlighted JSON tree (collapsible nodes >20 items)
{ value: unknown; key?: string; depth?: number; collapsed?: boolean; onToggle?: (path: string) => void }

// HexPreview — binary body viewer
{ base64: string; maxBytes?: number }   // default 2048 bytes rendered

// Tabs
{ tabs: { id: string; label: string; badge?: number | string }[]; active: string; onChange: (id: string) => void }

// EmptyState
{ icon?: string; title: string; hint?: string; children?: Snippet }

// ConnectionBanner — SSE status strip
{ state: 'live' | 'connecting' | 'offline'; onRetry?: () => void }

// ToastHost — global runic toast store consumer
{ } // reads $toasts from stores; toasts: { id, kind: 'ok'|'err'|'warn', message }

// SplitPane — draggable two-pane container (degrades to stacked <768px)
{ left: Snippet; right: Snippet; initialSplit?: number /*0..1*/; minPanePx?: number }

// FilterBar — method checkboxes + text search + size range
{ methods: string[]; onMethodsChange: (m: string[]) => void; query: string; onQueryChange: (q: string) => void; total: number; visible: number }

// ConfirmDialog
{ open: boolean; title: string; message: string; confirmLabel: string; danger?: boolean; onConfirm: () => void; onCancel: () => void }
```

### 5. Behavior Contracts

- `RequestRow` renders: MethodPill · status (if known) · path (mono, ellipsized) · relative timestamp (`12s ago`, title = absolute RFC 3339) · size. Selected row uses `--bg-elevated` + left 2px `--accent-blue` border. New rows animate in with 150ms background flash (`--accent-blue` fading to transparent); auto-scroll pauses if the user has scrolled up, with a "N new — jump to latest" pill.
- `PayloadViewer` auto-selects tab: JSON → pretty (JsonView, default all collapsed beyond depth 2), `application/x-www-form-urlencoded` → form table, binary → HexPreview, else raw text. Truncation shows a `--warning` notice: "Body truncated at limit (X of ~Y bytes)".
- Copy interactions always use the async Clipboard API with a `document.execCommand('copy')` fallback in non-secure contexts, surfaced through `CopyButton`.
- JSON highlighting is implemented as a small tokenizer over the serialized JSON (no heavy dependency), mapping to `--syn-*` colors; large payloads (>256 KiB) render raw with a "format" action instead of auto-pretty-printing.

---

##### specs/03-endpoint-tunnel-and-capture.md

## Feature Module 1 — Endpoint Tunnel & Capture

### 1. Bin / Endpoint Creation

- UI: Home screen "Create bin" → `POST /api/bins`. Response returns the bin and its capture URL. The capture URL is `{publicBase}/hook/{slug}` where `publicBase` comes from env `PUBLIC_BASE_URL` (default `http://localhost:8112` in dev; the nginx host in prod) and is displayed with a CopyButton and QR code for phone-targeted testing.
- Slug generation: 16 bytes from `OsRng` → base62, take 14 chars → e.g. `hK2m9xQpL4tRvB`. If `customSuffix` is supplied and passes `[a-z0-9-]{3,32}`, final slug = `{random}-{suffix}`. Uniqueness enforced by the UNIQUE constraint with up to 3 regeneration retries.
- Creation request: `{ name?, ttlSeconds?, maxRequests?, customSuffix? }` — validated server-side (ttl 60–604800, maxRequests 1–5000).

### 2. Catch-All Capture Route Algorithm

```
Handler: axum any("/hook/:slug") + any("/hook/:slug/*rest")
1. Resolve slug → bin (single indexed lookup). If none → 404 envelope (plain JSON, no CORS implications for curl-style callers).
2. If bin locked or expired → 410 Gone, plain JSON body { error: "bin expired or locked" } (webhook senders may log this; no envelope requirement on capture responses).
3. Rate limit check (per-IP global + per-bin). 429 with Retry-After if exceeded. The rejected attempt is ALSO stored as a capture with meta so the user can see throttled hits (stored row flagged via header x-wi-disposition: rate-limited).
4. Read the full raw body with the configured limit (2 MiB default):
   - Content-Length known and > limit → drain up to limit, mark truncated.
   - Chunked/streamed (no Content-Length) → read incrementally until limit or EOF; body_truncated set if limit hit.
5. Build record:
   - method = http method, uppercased.
   - path = "/{rest...}" joined, "/" for root.
   - query = parsed pairs into { key: [v1, v2...] }, order preserved.
   - headers = ordered map; duplicate names comma-joined; hop-by-hop headers (connection, transfer-encoding, keep-alive) still recorded but flagged in a reserved "__hopByHop" note — record everything, never drop.
   - content_type = Content-Type trimmed; user_agent from User-Agent.
   - body bytes: if valid UTF-8 → body_encoding 'utf8' stored as TEXT; else 'base64' (stored BLOB + encoding flag); empty body → 'none'.
   - size_bytes = actual byte length; declared_size = Content-Length if present.
   - source_ip = client IP (x-forwarded-for first entry only when the peer is a configured trusted proxy, else socket addr).
6. Transaction: insert request row + update bin request_count/last_activity_at; enforce max_requests (trim oldest).
7. Broadcast `CaptureEvent::Capture(summary)` on the slug's broadcast channel (non-blocking send; lagging subscribers simply miss frames and heal via cursor).
8. Respond 200 with empty body (or tiny `ok` text) — critical: respond to the webhook sender as fast as possible; persistence + broadcast happen in the same handler task but the response is sent after the txn commit (webhook senders that treat non-2xx as failure need the commit to be durable first).
```

### 3. SSE Live-Push Design

- Endpoint: `GET /api/events/:slug` (also `GET /api/events` for the "all bins" dashboard view). Response: `text/event-stream`, `Cache-Control: no-cache`, `Connection: keep-alive`, CORS allows 5112 origin.
- Subscribe: a `tokio::sync::broadcast::Sender<CaptureEvent>` lives in `AppState` with capacity 256 per-slug channels; SSE handler holds a `Receiver`, forwards non-Lagged events as `event: <type>\ndata: <json>\n\n`. On `Lagged`, sends a `resync` event containing the latest cursor; client refetches.
- Keepalive: `ping` comment frame every 30s; server-side timeout closes idle streams after 10 min (client auto-reconnects, standard EventSource behavior).
- Frame payloads are `RequestSummary` (no body) — full detail is fetched on selection. Cursor = last `seq` seen; `GET /api/bins/:slug/requests?after=<seq>&limit=100` heals gaps.

### 4. REST Endpoint Contracts (all responses use ApiResponseEnvelope unless noted)

| Method | Path | Request | Response (data) | Statuses |
|---|---|---|---|---|
| POST | `/api/bins` | `CreateBinInput` | `Bin` (+ `captureUrl`) | 201, 400 validation, 429 |
| GET | `/api/bins` | — (query: `page`, `limit`) | `Bin[]` | 200 |
| GET | `/api/bins/:slug` | — | `Bin` | 200, 404 |
| PATCH | `/api/bins/:slug` | `{ name?, isLocked?, ttlSeconds?, maxRequests? }` | `Bin` | 200, 400, 404 |
| DELETE | `/api/bins/:slug` | — | `null` | 204, 404 |
| POST | `/api/bins/:slug/clear` | — | `{ deleted: number }` | 200, 404 |
| GET | `/api/bins/:slug/requests` | query: `after?` (seq cursor), `limit?` (≤200, default 50), `method?`, `q?` | `RequestSummary[]` | 200, 404 |
| GET | `/api/requests/:id` | — | `CapturedRequest` (full) | 200, 404 |
| DELETE | `/api/requests/:id` | — | `null` | 204, 404 |
| POST | `/api/requests/:id/replay` | `ReplayInput` | `ReplayResult` | 200, 400, 404, 429 |
| GET | `/api/requests/:id/curl` | — | `{ command: string }` | 200, 404 |
| GET | `/api/events/:slug` | — (SSE) | SSE stream | 200 (stream), 404 |
| GET | `/api/health` | — | `{ ok: true, db: 'up' }` | 200, 503 |

Error bodies: `error: { code, message, details? }` per specs/01 enums; `rate_limited` includes `retryAfterSecs` and HTTP `Retry-After`; `payload_too_large` includes `limitBytes`.

### 5. Edge Cases

- **Binary bodies:** stored as BLOB with `body_encoding='base64'`; inspector shows HexPreview + detected mime guess; JSON parsing skipped; size accurate from bytes.
- **Huge payloads:** over limit → truncated storage + `body_truncated=true` + warning banner in UI; `declared_size` preserved so the user can see true sender size. Over the hard 10 MiB cap the capture is stored as header-only stub (`body_encoding='none'`).
- **Chunked encoding:** Axum/hyper de-chunks transparently; recorded body is the de-chunked stream; `transfer-encoding: chunked` remains visible in the headers table.
- **Webhook-source oddities:** duplicate headers (comma-joined, order preserved); repeated query keys become arrays; missing Content-Type → raw tab default; invalid UTF-8 declared as JSON → falls back to hex view; `Expect: 100-continue` handled by hyper natively; webhooks that `HEAD`/`OPTIONS` the hook URL are captured like any method; extremely long paths/queries are truncated at 8 KiB per field with an ellipsis marker recorded in `__truncated`; gzip/brotli request bodies (rare, non-standard for webhooks) are stored as received — content-encoding header makes it inspectable, we do not attempt decode; capture response is always `200` with empty body unless the bin is gone/locked, so strict senders (Stripe, GitHub, Shopify) mark delivery successful.
- **Clock:** `received_at` uses server UTC; a monotonic per-bin `seq` guarantees stable ordering even for same-millisecond bursts.

---

##### specs/04-request-inspector-and-replay.md

## Feature Module 2 — Request Inspector & Replay

### 1. Request Detail View

- Selecting a `RequestRow` fetches `GET /api/requests/:id` (full `CapturedRequest`); the detail is cached in a runes map keyed by id, invalidated on bin clear/delete.
- Layout: header strip (MethodPill, path, relative+absolute time, source IP, size, Content-Type, StatusPill if this row is a replay result) then tabs:
  - **Headers** — `HeaderTable` of request headers, search box, ordered as received.
  - **Payload** — `PayloadViewer` (pretty/raw/preview auto-selection per specs/02).
  - **Query** — key/value table of `query` arrays.
  - **Replay** — replay composer (below) or, if `replayOf` is set, a link back to the parent capture plus the stored `ReplayResult` summary.
- Actions toolbar: CopyButton (URL), curl export, replay, delete (ConfirmDialog), raw JSON download (full record as a `.json` file).

### 2. Replay-to-Target Workflow

1. User opens the Replay tab, enters `targetUrl` (required, must be http/https; SSRF guard optionally rejects loopback/private CIDRs per config), optionally overrides method, edits headers via an editable key/value table (`headerOverrides`, `dropHeaders`), and optionally edits the body (`bodyOverride`, utf8 only — disabled for binary captures with an explanatory hint).
2. `POST /api/requests/:id/replay` — backend reconstructs the outbound request from the stored capture (original method/headers/body unless overridden; always strips hop-by-hop headers and `Host`; the original capture's `host` header is never forwarded), executes it with a 15s timeout, and stores the **result as a new capture row in the same bin** (`replay_of = original id`) so the response is inspectable in the live feed like any webhook.
3. Response: `ReplayResult` (status, duration, response headers, 8 KiB body preview, transport error). UI shows an inline result card: StatusPill, duration, response headers table, preview body; a "View as capture" link selects the replay row in the feed.
4. Rate limit: 10 replays/min/IP. Errors: 400 invalid URL/override conflict; 404 unknown request; transport failures return 200 with `error` populated (the attempt itself succeeded as an operation).
5. Multi-hop caution: replays of replay rows are allowed (source body = the replay request's body), but the UI labels them "Replay of a replay".

### 3. curl Export Shape

`GET /api/requests/:id/curl` returns a shell-ready command reconstructing the original request:

```
curl -X POST 'http://localhost:8112/hook/hK2m9xQpL4tRvB/orders' \
  --header 'content-type: application/json' \
  --header 'x-github-event: push' \
  --data-raw '{"action":"opened","number":42}'
```

Rules: single-quoted shell-safe escaping (`'` inside values → `'\''`); binary bodies → `--data-binary` with a base64 note comment (`# body was binary (image/png, 12,345 bytes) — export via the download action`); truncated bodies include a `# truncated` comment; header order preserved; query embedded in the URL; multi-value query keys serialized as repeated params. Frontend CopyButton copies `data.command`.

### 4. Bin Deletion / Retention Admin

- Per-bin settings drawer (≥1024px third column; drawer elsewhere): rename, lock/unlock (`isLocked` → captures get 410), adjust TTL and maxRequests, "Clear requests" (ConfirmDialog, `POST /clear`), "Delete bin" (ConfirmDialog, 204; navigates home; live feed shows `bin-expired` then stops).
- Admin panel lists all bins with request counts, last activity, expiry countdown, per-row actions; aggregate telemetry cards: total captures today, bytes stored, active bins, oldest pending TTL sweep.
- Retention sweeps (specs/01 policy) surface in the UI: expired bins disappear from the list with a toast "Bin expired and removed (retention policy)".

### 5. Filtering & Search

- `FilterBar` state lives in a rune store per bin: method multi-select, free-text `q` (matches method/path/header names/values/content-type via SQL `LIKE` on the JSON columns), size range, and "hide replays" toggle.
- Server-side filtering via `/api/bins/:slug/requests` query params; client-side refinement for the already-loaded window; visible/total counts shown in the bar.
- Deep-linking: `/bin/:slug?r=:requestId` opens the workspace with that request selected; filters serialize to the query string for shareable views.

### 6. Telemetry (in-app)

- Bin workspace toolbar shows: capture count, bytes total, requests/min sparkline (last 10 min, computed from the live feed), SSE connection state (ConnectionBanner).
- Per-request: receive latency relative to bin creation, body size vs declared size (mismatch flagged when truncation suspected).

### 7. Error Handling

- 404 for a deleted/expired bin → full-screen EmptyState "This bin no longer exists" + create-new CTA; SSE stream to it closes cleanly.
- 410 while watching a locked bin → ConnectionBanner switches to `offline` with message "Bin locked — captures rejected"; unlock via settings without reload.
- Replay transport failure (DNS, timeout, TLS) → warning card with the error string; the capture row is still stored with `body_encoding='none'` and a synthetic status null so the attempt is auditable.
- Inspector fetch failure → inline retry in the pane (3 attempts, exponential backoff) then ErrorBoundary fallback with "Retry" — the live feed keeps working independently.
- Clipboard unavailable (insecure context) → toast prompting manual copy with the value shown in a selectable code block.


## Audit hardening (verified)
- Runtime ports are immutable: frontend `5112`, backend `8112`, database `embedded-sqlite`; CORS allows `http://localhost:5112` only.
- Tailwind CSS v4 is mandatory: use `@import "tailwindcss";` and an inline `@theme` block; no `tailwind.config.js` or legacy directives.
- Mobile-first acceptance is explicit at 360px, 390px, and 430px card layouts; every interactive control has a minimum 44x44px touch envelope.
- API contracts include versioned DTOs, validation/error envelopes, pagination, and matching persistence DDL/ORM migrations with no placeholders.
