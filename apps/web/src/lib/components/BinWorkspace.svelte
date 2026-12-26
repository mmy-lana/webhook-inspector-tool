<script lang="ts">
  import type { Bin } from '@webhook-inspector/shared';
  import { api } from '../api/client';
  import { SseClient, type ConnectionState } from '../sse/client';
  import { feed, resetFeed, upsertRequest, clearFeed, sortFeedBySeq } from '../stores/app.svelte';
  import RequestRow from './RequestRow.svelte';
  import ConnectionBanner from './ConnectionBanner.svelte';
  import FilterBar from './FilterBar.svelte';
  import { filterRequests } from '../requestFilter';
  import EmptyState from './EmptyState.svelte';
  import IconButton from './IconButton.svelte';
  import CopyButton from './CopyButton.svelte';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import SplitPane from './SplitPane.svelte';
  import RequestInspector from './RequestInspector.svelte';
  import Button from './Button.svelte';
  import { invalidateAllRequests } from '../stores/detail-cache';
  import { pushToast } from '../stores/app.svelte';

  let { bin, onBack, initialRequestId = null }: { bin: Bin; onBack: () => void; initialRequestId?: string | null } = $props();

  let sse: SseClient | null = null;
  let listEl: HTMLElement | null = null;
  let atBottom = $state(true);
  let newIds = $state<Set<string>>(new Set());
  let filterQuery = $state('');
  let filterMethods = $state<string[]>([]);
  let confirmingClear = $state(false);
  let confirmingDeleteBin = $state(false);
  let settingsOpen = $state(false);
  let settingsName = $state('');
  let settingsTtl = $state(86400);
  let settingsMax = $state(500);
  let settingsLocked = $state(false);
  let loading = $state(true);
  let lastSeq = $state(0);

  const captureUrl = $derived(bin.captureUrl ?? `http://localhost:8112/hook/${bin.slug}`);

  const visible = $derived(
    filterRequests(feed.requests, { query: filterQuery, methods: filterMethods }),
  );

  async function loadHistory(): Promise<void> {
    loading = true;
    try {
      const res = await api.listRequests(bin.slug, { limit: 200 });
      feed.requests = res.data;
      lastSeq = res.data[0]?.seq ?? 0;
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'failed to load requests');
    } finally {
      loading = false;
    }
  }

  function connect(): void {
    sse?.close();
    sse = new SseClient(`/api/events/${encodeURIComponent(bin.slug)}`, {
      onEvent: (event) => {
        if (event.type === 'capture') {
          if (event.request.seq > lastSeq + 1) {
            // gap — heal via cursor refetch
            void loadHistory();
            return;
          }
          lastSeq = Math.max(lastSeq, event.request.seq);
          upsertRequest(event.request);
          newIds = new Set([...newIds, event.request.id]);
        } else if (event.type === 'bin-cleared') {
          clearFeed();
          lastSeq = 0;
        }
      },
      onState: (s) => (feed.connection = s),
      onResync: () => void loadHistory(),
    });
    sse.connect();
  }

  function onScroll(): void {
    if (!listEl) return;
    atBottom = listEl.scrollHeight - listEl.scrollTop - listEl.clientHeight < 40;
    if (atBottom) feed.pendingNew = 0;
  }

  function jumpToLatest(): void {
    if (!listEl) return;
    listEl.scrollTop = 0;
    feed.paused = false;
    feed.pendingNew = 0;
  }

  function onSelect(id: string): void {
    feed.selectedId = feed.selectedId === id ? null : id;
  }

  async function onDeleteRequest(id: string): Promise<void> {
    try {
      await api.deleteRequest(id);
      const idx = feed.requests.findIndex((r) => r.id === id);
      if (idx >= 0) feed.requests.splice(idx, 1);
      pushToast('ok', 'request deleted');
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'delete failed');
    }
  }

  async function clearBin(): Promise<void> {
    confirmingClear = false;
    try {
      await api.clearBin(bin.slug);
      clearFeed();
      lastSeq = 0;
      pushToast('ok', 'bin cleared');
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'clear failed');
    }
  }

  function openSettings(): void {
    settingsName = bin.name ?? '';
    settingsTtl = bin.ttlSeconds;
    settingsMax = bin.maxRequests;
    settingsLocked = bin.isLocked;
    settingsOpen = true;
  }

  async function saveSettings(): Promise<void> {
    try {
      const res = await api.patchBin(bin.slug, {
        name: settingsName || undefined,
        ttlSeconds: settingsTtl,
        maxRequests: settingsMax,
        isLocked: settingsLocked,
      });
      Object.assign(bin, res.data);
      settingsOpen = false;
      pushToast('ok', 'bin updated');
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'update failed');
    }
  }

  async function deleteBin(): Promise<void> {
    confirmingDeleteBin = false;
    try {
      await api.deleteBin(bin.slug);
      invalidateAllRequests();
      pushToast('ok', 'bin deleted');
      onBack();
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'delete failed');
    }
  }

  $effect(() => {
    resetFeed();
    if (initialRequestId) feed.selectedId = initialRequestId;
    void loadHistory();
    connect();
    return () => sse?.close();
  });

  function onKeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape') {
      if (settingsOpen) settingsOpen = false;
      else if (confirmingClear || confirmingDeleteBin) {
        confirmingClear = false;
        confirmingDeleteBin = false;
      } else if (feed.selectedId) feed.selectedId = null;
      else onBack();
    } else if (e.key === 'j' || e.key === 'k') {
      // j/k move selection down/up through the visible feed
      if (!visible.length || document.activeElement?.tagName === 'INPUT' || document.activeElement?.tagName === 'TEXTAREA') return;
      const idx = visible.findIndex((r) => r.id === feed.selectedId);
      const next = e.key === 'j' ? Math.min(visible.length - 1, idx + 1) : Math.max(0, idx - 1);
      feed.selectedId = visible[next]?.id ?? null;
      document.querySelector(`[aria-label="Request ${visible[next]?.method} ${visible[next]?.path}"]`)?.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

<div class="workspace">
  <header class="bin-header">
    <IconButton icon="close" ariaLabel="Close bin" onClick={onBack} />
    <div class="url-line">
      <code class="url" title={captureUrl}>{captureUrl}</code>
      <CopyButton value={captureUrl} label="Copy URL" />
      <IconButton icon="refresh" ariaLabel="Refresh" onClick={() => { void loadHistory(); connect(); }} />
      <IconButton icon="trash" ariaLabel="Clear bin" onClick={() => (confirmingClear = true)} />
      <IconButton icon="settings" ariaLabel="Bin settings" onClick={openSettings} />
    </div>
    <span class="counts">{visible.length} requests</span>
    <!-- Always-visible SSE state: the banner only appears when the stream is not
        live, which used to leave "connected" indistinguishable from "never
        connected". -->
    <span class="sse-status" data-state={feed.connection} role="status" aria-live="polite">
      <span class="sse-dot" aria-hidden="true"></span>{feed.connection === 'live' ? 'Live' : feed.connection === 'connecting' ? 'Listening…' : 'Reconnecting…'}
    </span>
  </header>

  <SplitPane initialSplit={0.45} minPanePx={320}>
    {#snippet left()}
    <div class="feed-col">
      <ConnectionBanner state={feed.connection} onRetry={connect} />
      <FilterBar
        methods={filterMethods}
        onMethodsChange={(m) => (filterMethods = m)}
        query={filterQuery}
        onQueryChange={(q) => (filterQuery = q)}
        total={feed.requests.length}
        visible={visible.length}
      />
      {#if !atBottom && feed.pendingNew > 0}
        <button type="button" class="jump-pill" onclick={jumpToLatest}>
          {feed.pendingNew} new — jump to latest
        </button>
      {/if}
      <div class="list" bind:this={listEl} onscroll={onScroll}>
        {#if loading}
          <div class="loading">loading…</div>
        {:else}
          {#each visible as r (r.id)}
            <RequestRow
              request={r}
              selected={feed.selectedId === r.id}
              onSelect={onSelect}
              onDelete={onDeleteRequest}
              flash={newIds.has(r.id)}
            />
          {:else}
            <EmptyState
              icon="◉"
              title="No captures yet"
              hint="Point a webhook at the URL above — requests appear here live over SSE."
            />
          {/each}
        {/if}
      </div>
    </div>
    {/snippet}
    {#snippet right()}
      {#if feed.selectedId}
        <RequestInspector
          requestId={feed.selectedId}
          onClose={() => (feed.selectedId = null)}
          onDeleted={(id) => {
            const idx = feed.requests.findIndex((r) => r.id === id);
            if (idx >= 0) feed.requests.splice(idx, 1);
            feed.selectedId = null;
          }}
        />
      {:else}
        <EmptyState
          icon="⌕"
          title="Select a request"
          hint="Pick a row in the live feed to inspect headers, payload, query — replay it or export curl."
        />
      {/if}
    {/snippet}
  </SplitPane>

  {#if settingsOpen}
    <div class="settings-drawer">
      <div class="settings-head">
        <span>Bin settings</span>
        <IconButton icon="close" ariaLabel="Close settings" onClick={() => (settingsOpen = false)} />
      </div>
      <label class="field"><span>Name</span><input type="text" bind:value={settingsName} /></label>
      <label class="field"><span>TTL (seconds, 60–604800)</span><input type="number" bind:value={settingsTtl} min="60" max="604800" /></label>
      <label class="field"><span>Max requests (1–5000)</span><input type="number" bind:value={settingsMax} min="1" max="5000" /></label>
      <label class="field row"><input type="checkbox" bind:checked={settingsLocked} /><span>Locked (captures get 410 Gone)</span></label>
      <p class="hint">Created {bin.createdAt} · {feed.requests.length} stored</p>
      <div class="settings-actions">
        <Button text="Save" variant="primary" onClick={saveSettings} />
        <Button text="Delete bin" variant="danger" onClick={() => (confirmingDeleteBin = true)} />
      </div>
    </div>
  {/if}

  </div>

<svelte:window onkeydown={onKeydown} />

<ConfirmDialog
  open={confirmingClear}
  title="Clear bin"
  message={`Delete all ${feed.requests.length} captured requests in this bin?`}
  confirmLabel="Clear"
  danger
  onConfirm={clearBin}
  onCancel={() => (confirmingClear = false)}
/>

<ConfirmDialog
  open={confirmingDeleteBin}
  title="Delete bin"
  message="The bin URL stops working immediately and all captures are removed."
  confirmLabel="Delete bin"
  danger
  onConfirm={deleteBin}
  onCancel={() => (confirmingDeleteBin = false)}
/>

<style>
  .workspace {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  .bin-header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--color-border-subtle);
    background: var(--color-panel);
    flex-wrap: wrap;
  }
  .url-line {
    display: flex;
    align-items: center;
    gap: 4px;
    flex: 1;
    min-width: 0;
  }
  .url {
    background: var(--color-input);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    padding: 6px 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
    min-width: 0;
  }
  .counts {
    color: var(--color-text-faint);
    white-space: nowrap;
  }
  .sse-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-code);
    white-space: nowrap;
  }
  .sse-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--color-ok, var(--color-good, #3fb950));
  }
  .sse-status[data-state='connecting'] .sse-dot { background: var(--color-text-muted); }
  .sse-status[data-state='offline'] .sse-dot { background: var(--color-err); }
  .feed-col {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
  }
  .jump-pill {
    align-self: center;
    margin: 6px 0 0;
    background: var(--color-accent);
    color: #141414;
    border: none;
    border-radius: 999px;
    padding: 4px 14px;
    min-height: 32px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
    cursor: pointer;
    z-index: 5;
  }
  .list {
    overflow-y: auto;
    flex: 1;
    background: var(--color-panel);
  }
  .loading {
    color: var(--color-text-faint);
    padding: 12px;
    font-family: var(--font-mono);
  }
  .settings-drawer {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    width: min(360px, 90vw);
    background: var(--color-panel);
    border-left: 1px solid var(--color-border-strong);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    z-index: 40;
    overflow: auto;
    font-family: var(--font-mono);
  }
  .settings-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 14px;
  }
  .field { display: flex; flex-direction: column; gap: 3px; font-size: 12px; color: var(--color-text-muted); }
  .field.row { flex-direction: row; align-items: center; gap: 8px; }
  .field input[type='text'], .field input[type='number'] {
    background: var(--color-input);
    border: 1px solid var(--color-border-subtle);
    color: var(--color-text);
    border-radius: var(--radius-panel);
    padding: 8px 10px;
    font-family: var(--font-mono);
  }
  .hint { color: var(--color-text-faint); font-size: 11px; }
  .settings-actions { display: flex; gap: 8px; margin-top: auto; }
</style>
