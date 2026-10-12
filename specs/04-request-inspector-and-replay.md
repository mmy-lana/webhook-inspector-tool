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
