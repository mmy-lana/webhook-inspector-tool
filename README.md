# Webhook Inspector

A developer tool for inspecting webhooks in real time. Create a short-lived
"bin" (an unguessable endpoint URL), point third-party services at it, and
watch every incoming HTTP request appear live via SSE. Each capture can be
inspected (method, path, query, headers, parsed JSON payload, raw body, hex
view for binary bodies, timing, source IP), replayed to a configured target
URL, and exported as `curl`.

## Stack

| Layer     | Tech                                                                |
|-----------|---------------------------------------------------------------------|
| Frontend  | Svelte 5 (runes) SPA + Vite + Tailwind CSS v4 (`apps/web`)          |
| Shared    | TypeScript DTOs + validation (`packages/shared`)                    |
| Backend   | Rust — Axum + Tokio + rusqlite (embedded SQLite) (`apps/api`)       |
| Storage   | Single SQLite file (WAL mode), no external DB service               |
| Ops       | Docker Compose: nginx (5112) → Axum (8112), healthchecks on both    |

## Run (development)

```bash
pnpm install --store-dir .pnpm-store

# backend (needs a Rust toolchain, or see Docker below)
cd apps/api && cargo run --release     # listens on 0.0.0.0:8112

# frontend
pnpm --filter @webhook-inspector/web dev   # Vite on http://localhost:5112
```

Vite proxies `/api/*` and `/sse/*` to `127.0.0.1:8112`; the browser only ever
talks to port 5112.

## Run (Docker)

```bash
cd docker
docker-compose -f docker-compose.yml up -d --build
# frontend: http://localhost:5112   backend: http://localhost:8112
```

The compose project name is `webhook-inspector-tool` (never the default label
`docker`). SQLite lives in the named volume `sqlite-data` mounted at `/data`
inside the backend container — there is deliberately no external DB port.

## Environment reference

| Variable              | Default                        | Used by   | Meaning                                        |
|-----------------------|--------------------------------|-----------|------------------------------------------------|
| `FE_PORT`             | `5112`                         | web       | Vite dev server port                           |
| `API_PORT`            | `8112`                         | api       | Axum listener port                             |
| `DATABASE_URL`        | `file:local.db`                | api       | SQLite file (`file:`/`sqlite:` prefix stripped)|
| `CORS_ORIGIN`         | `http://localhost:5112`        | api       | Comma-separated allowed origins                |
| `PUBLIC_BASE_URL`     | `http://localhost:8112`        | api       | Base for capture URLs shown in the UI          |
| `SEED_DEMO`           | `false`                        | api       | Seed one demo bin on first boot (never in prod)|
| `APP_ENV`             | `development`                  | api       | `production` disables seeding                  |
| `BODY_LIMIT_BYTES`    | `2097152` (2 MiB)              | api       | Soft capture body limit (truncates, not rejects)|
| `MAX_BODY_BYTES`      | `10485760` (10 MiB)            | api       | Hard cap; past it captures store header-only   |
| `TRUSTED_PROXIES`     | `127.0.0.1,::1`                | api       | Peers whose `x-forwarded-for` is honored       |
| `REPLAY_ALLOW_PRIVATE`| `true`                        | api       | `false` blocks loopback/private replay targets |

## Retention & limits

| Concern                  | Value                                        |
|--------------------------|----------------------------------------------|
| Default bin TTL          | 24 h (configurable 60 s – 7 d per bin)       |
| Default max requests/bin | 500 (configurable 1 – 5000, hard max 5000)   |
| Capture body soft limit  | 2 MiB — larger bodies are stored truncated   |
| Capture body hard cap    | 10 MiB — header-only stub past this          |
| Per-bin storage          | trimmed oldest-first at `max_requests`       |
| Global row hard cap      | request rows older than 7 days are purged    |
| Retention sweep interval | every 5 minutes (bins past TTL/expiry, orphans)|
| Bin-create / replay caps | 64 KiB request bodies; bin create 10/min/IP; capture 120/min/IP per bin (240/min/IP global); replay 10/min/IP |
| SSE                      | 30 s keepalive `ping`; `resync` frame on missed events; clients heal via `?after=<seq>` cursor |
| Replay safety            | never forwards `Host`/`Cookie`/hop-by-hop headers; optional SSRF guard |

## API surface (all JSON responses use `ApiResponseEnvelope`)

- `POST /api/bins` — create bin (201) · `GET /api/bins` — list · `GET/PATCH/DELETE /api/bins/:slug`
- `POST /api/bins/:slug/clear` — delete all captures
- `GET /api/bins/:slug/requests?after=&limit=&method=&q=` — paged summaries
- `GET /api/requests/:id` — full capture · `DELETE /api/requests/:id`
- `GET /api/requests/:id/curl` — curl export · `POST /api/requests/:id/replay`
- `GET /api/events/:slug` — SSE live stream · `GET /api/events` — all bins
- `GET /api/health` — liveness + db readiness
- `ANY /hook/:slug[/*]` — the webhook capture endpoint (any method)

## Checks

- `pnpm -r build` — shared + web builds
- `pnpm --filter @webhook-inspector/web test` — vitest unit tests
- `cargo build --release` (in `apps/api`) — backend
- `apps/web/VISUAL_SMOKE.md` — manual design-system checklist

## Verification & limits

- Automated: 12 Rust store tests (`cargo test --locked`), 10 web unit tests, `svelte-check` 0 errors, web build.
- Local Docker stack verified end to end: nginx (5112) → Axum (8112) with the SQLite volume; bin create → capture → request detail → `curl` export → replay (with `replayOf` provenance) → SSE `capture` event over `/api/events/:slug`.
- Local/self-hosted only — there is no hosted demo. The SSE fan-out hub is in-memory and single-replica (no shared bus) and SQLite is a single-node file, so run one backend instance.
- `REPLAY_ALLOW_PRIVATE` defaults to `true` for local use; set it to `false` when replaying to third-party targets.
