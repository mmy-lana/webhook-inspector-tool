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
