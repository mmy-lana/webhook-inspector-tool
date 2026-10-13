<script lang="ts">
  import type { Bin } from '@webhook-inspector/shared';
  import { api } from '../api/client';
  import { SseClient, type ConnectionState } from '../sse/client';
  import { feed, resetFeed, upsertRequest, clearFeed, sortFeedBySeq } from '../stores/app.svelte';
  import RequestRow from './RequestRow.svelte';
  import ConnectionBanner from './ConnectionBanner.svelte';
  import EmptyState from './EmptyState.svelte';
  import IconButton from './IconButton.svelte';
  import CopyButton from './CopyButton.svelte';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import { pushToast } from '../stores/app.svelte';

  let { bin, onBack }: { bin: Bin; onBack: () => void } = $props();

  let sse: SseClient | null = null;
  let listEl: HTMLElement | null = null;
  let atBottom = $state(true);
  let newIds = $state<Set<string>>(new Set());
  let filterQuery = $state('');
  let filterMethods = $state<string[]>([]);
  let confirmingClear = $state(false);
  let loading = $state(true);
  let lastSeq = $state(0);

  const captureUrl = $derived(bin.captureUrl ?? `http://localhost:8112/hook/${bin.slug}`);

  const visible = $derived(
    feed.requests.filter(
      (r) =>
        (filterMethods.length === 0 || filterMethods.includes(r.method)) &&
        (!filterQuery || r.path.toLowerCase().includes(filterQuery.toLowerCase())),
    ),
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

  $effect(() => {
    resetFeed();
    void loadHistory();
    connect();
    return () => sse?.close();
  });
</script>

<div class="workspace">
  <header class="bin-header">
    <IconButton icon="close" ariaLabel="Close bin" onClick={onBack} />
    <div class="url-line">
      <code class="url" title={captureUrl}>{captureUrl}</code>
      <CopyButton value={captureUrl} label="Copy URL" />
      <IconButton icon="refresh" ariaLabel="Refresh" onClick={() => { void loadHistory(); connect(); }} />
      <IconButton icon="trash" ariaLabel="Clear bin" onClick={() => (confirmingClear = true)} />
    </div>
    <span class="counts">{visible.length} requests</span>
  </header>

  <div class="feed-col">
    <ConnectionBanner state={feed.connection} onRetry={connect} />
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
</div>

<ConfirmDialog
  open={confirmingClear}
  title="Clear bin"
  message={`Delete all ${feed.requests.length} captured requests in this bin?`}
  confirmLabel="Clear"
  danger
  onConfirm={clearBin}
  onCancel={() => (confirmingClear = false)}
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
</style>
