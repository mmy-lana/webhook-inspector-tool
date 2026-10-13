# Visual Smoke Checklist (specs/02)

Run against `pnpm dev` on http://localhost:5112 at each breakpoint:

## Tokens
- [ ] Dark theme only (`--color-base` #1e1e1e background), mono font on all data surfaces
- [ ] Focus ring: 2px `--color-accent` with 2px offset on tab-through
- [ ] Thin dark scrollbars in feed and inspector panes

## Atoms
- [ ] Button variants primary/ghost/danger; `touch` size ≥44px
- [ ] IconButton ≥44×44 hit area; `active` state accent-colored
- [ ] CopyButton shows "Copied" in success color for 1.5s
- [ ] Badge colors neutral/ok/warn/err/accent
- [ ] Spinner animates; aria-label "Loading"
- [ ] Tooltip appears on hover/focus, hidden on blur

## Molecules
- [ ] RequestRow: MethodPill · path (ellipsized) · relative time (title = absolute) · size; selected row `--bg-elevated` + 2px accent left border; new-row 150ms flash
- [ ] HeaderTable: sticky header row, filter box narrows rows
- [ ] PayloadViewer auto-tab: JSON→Pretty, form→Form, binary→Hex, else Raw; truncation warning banner
- [ ] JsonView collapsible nodes; collapse depth ≥2 by default
- [ ] StatusPill color per 2xx/3xx/4xx/5xx, null → ERR
- [ ] EmptyState with icon/title/hint
- [ ] ConnectionBanner: live hidden, connecting warn, offline err + retry
- [ ] ToastHost: ok/err/warn, auto-dismiss ~3.5s

## Responsive matrix (Emulation.setDeviceMetricsOverride in CDP)
- [ ] 360px: single column; bin URL card w/ copy; full-width 44px rows; inspector as full-screen sheet w/ back
- [ ] 390px: slug truncated with ellipsis + copy icon
- [ ] 430px: method pill + relative time on line 1, path on line 2
- [ ] 768px: two-pane side-by-side 45/55, draggable divider (drag disabled below 768)
- [ ] 1024px+: extra columns (size, content-type), persistent filter bar, max width 1600px centered

## A11y
- [ ] All interactive elements ≥44×44 on touch widths
- [ ] `touch-action: manipulation` set
- [ ] No hover-only affordances on ≤768 (copy/delete always visible)
