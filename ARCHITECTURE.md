# Architecture — webhook-inspector-tool

Frontend: svelte on port 5112. Backend: rust on port 8112. Database: embedded-sqlite. CORS allowlist: http://localhost:5112.

## Required topology
- `apps/web/` frontend with Tailwind v4 (`@import "tailwindcss"` and `@theme`).
- `apps/api/` native rust backend; its manifest and entrypoint are native to the runtime.
- `packages/shared/` versioned DTOs shared with the frontend.
- `docker/` deployment assets.

## Responsive contract
Cards must be verified at 360px, 390px, and 430px; controls reserve 44x44px minimum touch envelopes.

## Persistence and API
DDL/ORM migrations, DTOs, validation, pagination, and error envelopes are mandatory and must remain synchronized.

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
