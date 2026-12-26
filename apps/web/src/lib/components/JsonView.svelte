<script lang="ts">
  import { untrack } from 'svelte';
  import { tokenizeJson, TOKEN_CLASS } from '../highlight';
  // Svelte 5 replaces the old <svelte:self> with a self-import: a component can
  // render itself, which is what makes the tree actually recursive.
  import JsonView from './JsonView.svelte';

  let {
    value,
    key,
    depth = 0,
    defaultCollapsed = false,
    onToggle,
  }: {
    value: unknown;
    key?: string;
    depth?: number;
    /** Initial fold state for this node; children of depth >= 2 start folded. */
    defaultCollapsed?: boolean;
    onToggle?: (path: string) => void;
  } = $props();

  type Container = Record<string, unknown> | unknown[];

  const isContainer = (v: unknown): v is Container => v !== null && typeof v === 'object';

  // untrack: the fold state is deliberately a one-time initial value, not a
  // live mirror of a changing prop.
  let collapsed = $state(untrack(() => defaultCollapsed));
  const path = $derived(key ?? '$');

  const entries = $derived.by((): readonly (readonly [string, unknown])[] =>
    Array.isArray(value)
      ? value.map((v, i) => [String(i), v] as const)
      : isContainer(value)
        ? Object.entries(value)
        : [],
  );

  // Keys and string values are shown through JSON.stringify so quotes,
  // backslashes and control characters appear escaped. Everything is rendered
  // as Svelte text interpolation (never {@html}) so untrusted payloads stay
  // inert text.
  const quoted = (text: string): string => JSON.stringify(text);

  function toggle(): void {
    collapsed = !collapsed;
    onToggle?.(path);
  }
</script>

{#if isContainer(value)}
  <div class="node" style="margin-left: {depth === 0 ? 0 : 12}px">
    {#if entries.length === 0}
      <div class="empty">
        {#if key !== undefined}<span class="tok-key">{quoted(key)}</span><span class="tok-punct">: </span>{/if}
        <span class="tok-punct">{Array.isArray(value) ? '[]' : '{}'}</span><span class="tok-punct">{depth > 0 ? ',' : ''}</span>
      </div>
    {:else}
      <button
        type="button"
        class="caret"
        onclick={toggle}
        aria-expanded={!collapsed}
        aria-label={collapsed ? `Expand ${path}` : `Collapse ${path}`}
      >
        <span class="mark">{collapsed ? '+' : '-'}</span>
        {#if key !== undefined}<span class="tok-key">{quoted(key)}</span><span class="tok-punct">: </span>{/if}
        <span class="tok-punct"
          >{collapsed
            ? `${Array.isArray(value) ? '[' : '{'}${entries.length}${Array.isArray(value) ? ']' : '}'}`
            : Array.isArray(value)
              ? '['
              : '{'}</span
        >
      </button>
      {#if !collapsed}
        {#each entries as [k, v] (k)}
          <JsonView value={v} key={k} depth={depth + 1} defaultCollapsed={depth + 1 >= 2} {onToggle} />
        {/each}
        <div class="closing tok-punct" style="margin-left: 12px"
          >{Array.isArray(value) ? ']' : '}'}{depth > 0 ? ',' : ''}</div
        >
      {/if}
    {/if}
  </div>
{:else}
  <div class="leaf" style="margin-left: {depth === 0 ? 0 : 12}px">
    {#if key !== undefined}<span class="tok-key">{quoted(key)}</span><span class="tok-punct">: </span>{/if}
    {#if value === null || value === undefined}
      <span class="tok-null">null</span>
    {:else if typeof value === 'number'}
      <span class="tok-number">{Number.isFinite(value) ? String(value) : 'null'}</span>
    {:else if typeof value === 'boolean'}
      <span class="tok-boolean">{String(value)}</span>
    {:else if typeof value === 'string'}
      <span class="tok-string">{quoted(value)}</span>
    {:else}
      <span class="tok-string">{quoted(String(value))}</span>
    {/if}
    <span class="tok-punct">{depth > 0 ? ',' : ''}</span>
  </div>
{/if}

<style>
  .node,
  .leaf,
  .empty {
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
