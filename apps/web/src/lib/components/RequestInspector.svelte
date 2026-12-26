<script lang="ts">
  import type { CapturedRequest, ReplayInput, ReplayResult } from '@webhook-inspector/shared';
  import { api } from '../api/client';
  import { getCachedRequest, putCachedRequest, invalidateRequest, fetchWithRetry } from '../stores/detail-cache';
  import { pushToast } from '../stores/app.svelte';
  import MethodPill from './MethodPill.svelte';
  import StatusPill from './StatusPill.svelte';
  import HeaderTable from './HeaderTable.svelte';
  import PayloadViewer from './PayloadViewer.svelte';
  import Tabs from './Tabs.svelte';
  import IconButton from './IconButton.svelte';
  import CopyButton from './CopyButton.svelte';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import EmptyState from './EmptyState.svelte';
  import Spinner from './Spinner.svelte';
  import { relativeTime, formatBytes } from '../highlight';

  let { requestId, onClose, onDeleted }: { requestId: string; onClose: () => void; onDeleted: (id: string) => void } = $props();

  let detail = $state<CapturedRequest | null>(null);
  let loading = $state(!detail);
  let error = $state<string | null>(null);
  let tab = $state('headers');

  // replay composer state
  let targetUrl = $state('');
  let overrideMethod = $state('');
  let bodyOverride = $state('');
  let dropHeaders = $state('');
  let replaying = $state(false);
  let replayResult = $state<ReplayResult | null>(null);

  // settings
  let confirmingDelete = $state(false);

  async function load(): Promise<void> {
    loading = true;
    error = null;
    try {
      const res = await fetchWithRetry(() => api.getRequest(requestId));
      detail = res.data;
      putCachedRequest(res.data);
    } catch (e) {
      error = e instanceof Error ? e.message : 'failed to load request';
    } finally {
      loading = false;
    }
  }

  async function copyCurl(): Promise<void> {
    if (!detail) return;
    try {
      const res = await api.curlExport(detail.id);
      await navigator.clipboard.writeText(res.data.command).catch(() => {});
      pushToast('ok', 'curl command copied');
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'curl export failed');
    }
  }

  function downloadJson(): void {
    if (!detail) return;
    const blob = new Blob([JSON.stringify(detail, null, 2)], { type: 'application/json' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `${detail.id}.json`;
    a.click();
    URL.revokeObjectURL(a.href);
  }

  async function replay(): Promise<void> {
    if (!detail || !targetUrl) return;
    replaying = true;
    replayResult = null;
    try {
      const input: ReplayInput = { targetUrl };
      if (overrideMethod.trim()) input.method = overrideMethod.trim().toUpperCase();
      if (bodyOverride) input.bodyOverride = bodyOverride;
      if (dropHeaders.trim()) input.dropHeaders = dropHeaders.split(',').map((s) => s.trim());
      const res = await api.replay(detail.id, input);
      replayResult = res.data;
      pushToast(res.data.error ? 'warn' : 'ok', res.data.error ? `replay error: ${res.data.error}` : `replayed: ${res.data.status}`);
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'replay failed');
    } finally {
      replaying = false;
    }
  }

  async function deleteRequest(): Promise<void> {
    if (!detail) return;
    confirmingDelete = false;
    try {
      await api.deleteRequest(detail.id);
      invalidateRequest(detail.id);
      onDeleted(detail.id);
      pushToast('ok', 'request deleted');
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'delete failed');
    }
  }

  const tabs = $derived([
    { id: 'headers', label: 'Headers' },
    { id: 'payload', label: 'Payload' },
    { id: 'query', label: 'Query' },
    { id: 'replay', label: detail?.replayOf ? 'Replay of a replay' : 'Replay' },
  ]);

  const queryEntries = $derived(
    Object.entries(detail?.query ?? {}) as [string, string[]][],
  );

  $effect(() => {
    // Re-fetch when selection changes and detail is not cached.
    if (!getCachedRequest(requestId)) void load();
    else detail = getCachedRequest(requestId)!;
  });
</script>

{#if loading && !detail}
  <div class="loading"><Spinner /> loading request…</div>
{:else if error}
  <div class="error-pane">
    <p>{error}</p>
    <button type="button" onclick={load}>Retry</button>
  </div>
{:else if detail}
  <div class="inspector">
    <header class="strip">
      <IconButton icon="close" ariaLabel="Close inspector" onClick={onClose} />
      <MethodPill method={detail.method} />
      <code class="path" title={detail.path}>{detail.path}</code>
      {#if detail.replayOf}
        <span class="replay-tag">replay</span>
      {/if}
      <span class="meta">
        {relativeTime(detail.receivedAt)} · {detail.receivedAt} · {formatBytes(detail.sizeBytes)}
        {#if detail.sourceIp}· {detail.sourceIp}{/if}
        {#if detail.contentType}· {detail.contentType}{/if}
      </span>
      <span class="actions">
        <CopyButton value={detail.path} label="Copy path" compact />
        <IconButton icon="copy" ariaLabel="Copy curl command" onClick={copyCurl} />
        <IconButton icon="refresh" ariaLabel="Download raw JSON" onClick={downloadJson} />
        <IconButton icon="trash" ariaLabel="Delete request" onClick={() => (confirmingDelete = true)} />
      </span>
    </header>

    <Tabs {tabs} active={tab} onChange={(id) => (tab = id)} />

    <div class="tab-body">
      {#if tab === 'headers'}
        <HeaderTable headers={detail.headers} filterable maxHeight="50vh" />
      {:else if tab === 'payload'}
        <PayloadViewer
          bodyText={detail.bodyText}
          bodyBase64={detail.bodyBase64}
          encoding={detail.bodyEncoding}
          contentType={detail.contentType}
          parsedJson={detail.parsedJson}
          parsedForm={detail.parsedForm}
          truncated={detail.bodyTruncated}
          sizeBytes={detail.sizeBytes}
        />
      {:else if tab === 'query'}
        {#if queryEntries.length === 0}
          <EmptyState title="No query parameters" />
        {:else}
          <table class="kv">
            <thead><tr><th>Key</th><th>Values</th></tr></thead>
            <tbody>
              {#each queryEntries as [k, vals] (k)}
                <tr><td class="k">{k}</td><td>{vals.join(', ')}</td></tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {:else if tab === 'replay'}
        <div class="replay">
          {#if detail.replayOf}
            <p class="hint">This row is a replay result of <code>{detail.replayOf}</code>.</p>
          {/if}
          <label class="field">
            <span>Target URL (http/https)</span>
            <input type="url" bind:value={targetUrl} placeholder="https://example.com/hook" />
          </label>
          <label class="field">
            <span>Method override (optional)</span>
            <input type="text" bind:value={overrideMethod} placeholder={detail.method} />
          </label>
          <label class="field">
            <span>Drop headers (comma-separated names)</span>
            <input type="text" bind:value={dropHeaders} placeholder="cookie, x-internal-token" />
          </label>
          {#if detail.bodyEncoding === 'utf8' && detail.bodyText}
            <label class="field">
              <span>Body override (utf8)</span>
              <textarea rows="4" bind:value={bodyOverride} placeholder={detail.bodyText}></textarea>
            </label>
          {:else if detail.bodyEncoding === 'base64'}
            <p class="hint">Binary body — body override unavailable.</p>
          {/if}
          <button type="button" class="replay-btn" onclick={replay} disabled={replaying || !targetUrl}>
            {replaying ? 'Replaying…' : 'Replay to target'}
          </button>

          {#if replayResult}
            <div class="result" class:has-error={!!replayResult.error}>
              <div class="result-head">
                <StatusPill status={replayResult.error ? null : replayResult.status} />
                <span>{replayResult.durationMs} ms → {replayResult.targetUrl}</span>
              </div>
              {#if replayResult.error}
                <p class="err">{replayResult.error}</p>
              {/if}
              <HeaderTable headers={replayResult.responseHeaders} maxHeight="20vh" />
              {#if replayResult.responseBodyPreview}
                <pre class="preview">{replayResult.responseBodyPreview}</pre>
              {/if}
              {#if replayResult.requestId}
                <p class="hint">Stored as capture <code>{replayResult.requestId}</code> in the feed.</p>
              {/if}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>
{/if}

<ConfirmDialog
  open={confirmingDelete}
  title="Delete request"
  message="This capture row will be permanently deleted."
  confirmLabel="Delete"
  danger
  onConfirm={deleteRequest}
  onCancel={() => (confirmingDelete = false)}
/>

<style>
  .inspector {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
  }
  .loading,
  .error-pane {
    padding: 24px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .strip {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    border-bottom: 1px solid var(--color-border-subtle);
    flex-wrap: wrap;
    background: var(--color-panel);
  }
  .path {
    font-family: var(--font-mono);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 40%;
    min-width: 0;
  }
  @media (max-width: 640px) {
    /* A long URL keeps its own row instead of fighting the actions for it. */
    .strip { align-items: flex-start; gap: 4px 8px; }
    .path { max-width: 100%; flex: 1 1 100%; order: 2; }
    .meta { order: 3; flex-basis: 100%; }
    .actions { order: 1; margin-left: auto; }
  }
  .kv td, .kv th {
    overflow-wrap: anywhere;
    word-break: break-word;
  }
  .meta {
    color: var(--color-text-faint);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }
  .actions { display: flex; align-items: center; gap: 2px; }
  .replay-tag {
    color: var(--color-warn);
    border: 1px solid var(--color-warn);
    border-radius: 3px;
    font-size: 10px;
    padding: 0 4px;
  }
  .tab-body {
    padding: 10px 12px;
    overflow: auto;
    flex: 1;
    min-height: 0;
  }
  .kv {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
  .kv th, .kv td {
    text-align: left;
    border: 1px solid var(--color-border-subtle);
    padding: 4px 8px;
  }
  .kv th { background: var(--color-elevated); color: var(--color-text-muted); }
  .replay { display: flex; flex-direction: column; gap: 10px; max-width: 640px; }
  .field { display: flex; flex-direction: column; gap: 3px; font-family: var(--font-mono); font-size: 12px; color: var(--color-text-muted); }
  .field input, .field textarea {
    background: var(--color-input);
    border: 1px solid var(--color-border-subtle);
    color: var(--color-text);
    border-radius: var(--radius-panel);
    padding: 8px 10px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
  .replay-btn {
    align-self: flex-start;
    min-height: 44px;
    padding: 0 16px;
    background: var(--color-accent);
    color: #141414;
    border: none;
    border-radius: var(--radius-panel);
    font-family: var(--font-mono);
    cursor: pointer;
  }
  .replay-btn:disabled { opacity: 0.5; cursor: default; }
  .result {
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .result.has-error { border-color: var(--color-warn); }
  .result-head { display: flex; gap: 10px; align-items: center; font-family: var(--font-mono); font-size: var(--text-code); }
  .err { color: var(--color-warn); font-family: var(--font-mono); }
  .preview {
    background: var(--color-panel);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    padding: 8px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
    white-space: pre-wrap;
    word-break: break-all;
    max-height: 30vh;
    overflow: auto;
  }
  .hint { color: var(--color-text-faint); font-family: var(--font-mono); font-size: 12px; }
</style>
