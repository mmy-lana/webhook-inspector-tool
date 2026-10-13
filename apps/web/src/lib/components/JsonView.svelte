<script lang="ts">
  import { tokenizeJson, TOKEN_CLASS } from '../highlight';

  let {
    value,
    key,
    depth = 0,
    collapsed: initialCollapsed = false,
    onToggle,
  }: {
    value: unknown;
    key?: string;
    depth?: number;
    collapsed?: boolean;
    onToggle?: (path: string) => void;
  } = $props();

  let collapsed = $state(initialCollapsed);
  const path = $derived(key ?? '$');

  const isCollapsible = (v: unknown): v is Record<string, unknown> | unknown[] =>
    (v !== null && typeof v === 'object' && Object.keys(v as object).length > 0);

  const entries = $derived(
    Array.isArray(value)
      ? value.map((v, i) => [String(i), v] as const)
      : value !== null && typeof value === 'object'
        ? Object.entries(value as Record<string, unknown>)
        : [],
  );

  function toggle(): void {
    collapsed = !collapsed;
    onToggle?.(path);
  }
</script>

{#if isCollapsible(value)}
  <div class="node" style="margin-left: {depth === 0 ? 0 : 12}px">
    <button
      type="button"
      class="caret"
      onclick={toggle}
      aria-expanded={!collapsed}
      aria-label={collapsed ? `Expand ${path}` : `Collapse ${path}`}
    >
      <span class="mark">{collapsed ? '+' : '-'}</span>
      {#if key !== undefined}<span class="tok-key">"{key}"</span><span class="tok-punct">: </span>{/if}
      <span class="tok-punct">{collapsed ? (Array.isArray(value) ? `[${entries.length}]` : `{${entries.length}}`) : Array.isArray(value) ? '[' : '{'}</span>
    </button>
    {#if !collapsed}
      {#each entries as [k, v] (k)}
        <JsonView {value: v} key={k} depth={depth + 1} {onToggle} collapsed={depth + 1 >= 2} />
      {/each}
      <div class="closing tok-punct" style="margin-left: 12px">{Array.isArray(value) ? ']' : '}'}</div>
    {/if}
  </div>
{:else}
  <div class="leaf" style="margin-left: {depth === 0 ? 0 : 12}px">
    {#if key !== undefined}<span class="tok-key">"{key}"</span><span class="tok-punct">: </span>{/if}
    {#if value === null}
      <span class="tok-null">null</span>
    {:else if typeof value === 'number'}
      <span class="tok-number">{String(value)}</span>
    {:else if typeof value === 'boolean'}
      <span class="tok-boolean">{String(value)}</span>
    {:else}
      <span class="tok-string">"{String(value)}"</span>
    {/if}
    <span class="tok-punct">{depth > 0 ? ',' : ''}</span>
  </div>
{/if}

<style>
  .node,
  .leaf {
    font-family: var(--font-mono);
    font-size: var(--text-code);
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-all;
  }
  .caret {
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    color: inherit;
    font: inherit;
    min-height: 20px;
  }
  .mark {
    display: inline-block;
    width: 12px;
    color: var(--color-text-faint);
  }
  .tok-key { color: var(--color-syn-key); }
  .tok-string { color: var(--color-syn-string); }
  .tok-number { color: var(--color-syn-number); }
  .tok-boolean { color: var(--color-syn-boolean); }
  .tok-null { color: var(--color-syn-boolean); }
  .tok-punct { color: var(--color-text); }
</style>
