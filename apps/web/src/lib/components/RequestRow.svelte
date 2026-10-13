<script lang="ts">
  import type { RequestSummary } from '@webhook-inspector/shared';
  import MethodPill from './MethodPill.svelte';
  import { relativeTime, formatBytes } from '../highlight';

  let {
    request,
    selected,
    onSelect,
    onDelete,
    showMeta = false,
    flash = false,
  }: {
    request: RequestSummary;
    selected: boolean;
    onSelect: (id: string) => void;
    onDelete?: (id: string) => void;
    showMeta?: boolean;
    flash?: boolean;
  } = $props();
</script>

<div class="row" class:selected class:flash>
  <button
    type="button"
    class="row-main"
    onclick={() => onSelect(request.id)}
    aria-pressed={selected}
    aria-label={`Request ${request.method} ${request.path}`}
  >
    <span class="line1">
      <MethodPill method={request.method} />
      <code class="path" title={request.path}>{request.path}</code>
      <span class="time" title={request.receivedAt}>{relativeTime(request.receivedAt)}</span>
    </span>
    <span class="line2">
      <span class="size">{formatBytes(request.sizeBytes)}</span>
      {#if request.bodyTruncated}<span class="warn-flag">truncated</span>{/if}
      {#if showMeta && request.contentType}<span class="ct" title={request.contentType}>{request.contentType}</span>{/if}
    </span>
  </button>
  {#if onDelete}
    <button type="button" class="delete" onclick={() => onDelete(request.id)} aria-label="Delete request">×</button>
  {/if}
</div>

<style>
  .row {
    display: flex;
    align-items: stretch;
    border-bottom: 1px solid var(--color-border-subtle);
    min-height: 32px;
    position: relative;
  }
  .row.selected {
    background: var(--color-elevated);
    box-shadow: inset 2px 0 0 var(--color-accent);
  }
  .row.flash {
    animation: row-flash 150ms ease-out;
  }
  .row-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 1px;
    min-height: 44px;
    padding: 2px 10px;
    background: transparent;
    border: none;
    text-align: left;
    cursor: pointer;
    font-family: var(--font-mono);
    font-size: var(--text-row);
    color: var(--color-text);
    min-width: 0;
  }
  .line1,
  .line2 {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }
  .time {
    color: var(--color-text-faint);
    white-space: nowrap;
  }
  .size { color: var(--color-text-muted); }
  .ct {
    color: var(--color-text-faint);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .warn-flag { color: var(--color-warn); }
  .delete {
    width: var(--spacing-touch);
    min-height: 44px;
    background: transparent;
    border: none;
    color: var(--color-err);
    font-size: 16px;
    cursor: pointer;
    opacity: 0;
  }
  @media (max-width: 767px) {
    /* Copy/delete affordances always visible on touch (specs/02 §3) */
    .delete { opacity: 1; }
  }
  @media (min-width: 768px) {
    .row:hover .delete { opacity: 1; }
  }
</style>
