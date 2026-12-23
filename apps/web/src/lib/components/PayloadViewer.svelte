<script lang="ts">
  let {
    bodyText,
    bodyBase64,
    encoding,
    contentType,
    parsedJson,
    parsedForm,
    truncated,
    sizeBytes,
    defaultTab,
  }: {
    bodyText: string | null;
    bodyBase64: string | null;
    encoding: 'utf8' | 'base64' | 'none';
    contentType: string | null;
    parsedJson: unknown | null;
    parsedForm: Record<string, string[]> | null;
    truncated: boolean;
    sizeBytes: number;
    defaultTab?: 'pretty' | 'raw' | 'preview';
  } = $props();

  import JsonView from './JsonView.svelte';
  import HexPreview from './HexPreview.svelte';
  import Tabs from './Tabs.svelte';
  import { shouldAutoFormat, tokenizeJson, TOKEN_CLASS } from '../highlight';

  const ct = $derived((contentType ?? '').toLowerCase());
  const isJson = $derived(ct.includes('json'));
  const isForm = $derived(ct.includes('application/x-www-form-urlencoded'));

  const autoPretty = $derived(encoding === 'utf8' && shouldAutoFormat(parsedJson, sizeBytes) && isJson && parsedJson !== null);

  const tabs = $derived([
    ...(autoPretty ? [{ id: 'pretty', label: 'Pretty' }] : []),
    { id: 'raw', label: 'Raw' },
    ...(isForm && parsedForm ? [{ id: 'form', label: 'Form' }] : []),
    ...(encoding === 'base64' ? [{ id: 'hex', label: 'Hex' }] : []),
  ]);

  let active = $state<string | null>(null);
  const selected = $derived(active ?? defaultTab ?? (autoPretty ? 'pretty' : encoding === 'base64' ? 'hex' : 'raw'));

  const rawText = $derived(bodyText ?? '');
  const highlighted = $derived(tokenizeJson(rawText));
</script>

{#if truncated}
  <div class="notice" role="status">
    Body truncated at limit ({sizeBytes} of a larger payload stored)
  </div>
{/if}

{#if encoding === 'none' || sizeBytes === 0}
  <div class="empty-body">(no body)</div>
{:else}
  <Tabs {tabs} active={selected} onChange={(id) => (active = id)} />

  {#if selected === 'pretty' && autoPretty}
    <div class="viewer scroll">
      <JsonView value={parsedJson} />
    </div>
  {:else if selected === 'form' && parsedForm}
    <table class="form-table">
      <thead>
        <tr><th>Field</th><th>Values</th></tr>
      </thead>
      <tbody>
        {#each Object.entries(parsedForm) as [k, vals] (k)}
          <tr>
            <td class="tok-key">{k}</td>
            <td>{vals.join(', ')}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else if selected === 'hex' && bodyBase64}
    <HexPreview base64={bodyBase64} />
  {:else}
    <div class="viewer scroll">
      {#if isJson && encoding === 'utf8'}
        {#each highlighted as t, i (i)}<span class={TOKEN_CLASS[t.kind]}>{t.text}</span>{/each}
      {:else}
        {rawText}
      {/if}
    </div>
  {/if}
{/if}

<style>
  .notice {
    background: color-mix(in srgb, var(--color-warn) 12%, transparent);
    border: 1px solid var(--color-warn);
    color: var(--color-warn);
    padding: 4px 10px;
    border-radius: var(--radius-panel);
    margin-bottom: 8px;
    font-family: var(--font-mono);
  }
  .empty-body {
    color: var(--color-text-faint);
    font-family: var(--font-mono);
    padding: 8px 0;
  }
  .viewer {
    font-family: var(--font-mono);
    font-size: var(--text-code);
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-all;
    background: var(--color-panel);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    padding: 10px;
    max-height: 60vh;
  }
  .scroll { overflow: auto; }
  .form-table {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
  .form-table th,
  .form-table td {
    text-align: left;
    border: 1px solid var(--color-border-subtle);
    padding: 4px 8px;
  }
  .form-table th {
    color: var(--color-text-muted);
    background: var(--color-elevated);
  }
  .tok-key { color: var(--color-syn-key); }
  .tok-string { color: var(--color-syn-string); }
  .tok-number { color: var(--color-syn-number); }
  .tok-boolean { color: var(--color-syn-boolean); }
  .tok-null { color: var(--color-syn-boolean); }
  .tok-punct { color: var(--color-text); }
</style>
