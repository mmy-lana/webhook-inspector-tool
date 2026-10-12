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
