<script lang="ts">
  import { api } from './lib/api/client';
  import { SseClient, type ConnectionState } from './lib/sse/client';
  import CopyButton from './lib/components/CopyButton.svelte';
  import type { Bin, RequestSummary } from '@webhook-inspector/shared';

  let bin = $state<Bin | null>(null);
  let requests = $state<RequestSummary[]>([]);
  let connection = $state<ConnectionState>('connecting');
  let error = $state<string | null>(null);
  let creating = $state(false);
  let healthOk = $state<boolean | null>(null);

  let sse: SseClient | null = null;

  async function checkHealth(): Promise<void> {
    try {
      const res = await api.health();
      healthOk = res.data.ok;
    } catch {
      healthOk = false;
    }
  }

  async function loadRequests(slug: string): Promise<void> {
    const res = await api.listRequests(slug, { limit: 100 });
    requests = res.data;
  }

  async function createBin(): Promise<void> {
    creating = true;
    error = null;
    try {
      sse?.close();
      const res = await api.createBin({});
      bin = res.data;
      requests = [];
      if (bin) {
        sse = new SseClient(`/api/events/${encodeURIComponent(bin.slug)}`, {
          onEvent: (event) => {
            if (event.type === 'capture') {
              void loadRequests(bin!.slug);
            }
          },
          onState: (s) => (connection = s),
        });
        sse.connect();
        await loadRequests(bin.slug);
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      creating = false;
    }
  }

  $effect(() => {
    void checkHealth();
    return () => sse?.close();
  });
</script>

<main class="shell">
  <header class="toolbar">
    <h1>Webhook Inspector</h1>
    <span class="health" class:up={healthOk === true} class:down={healthOk === false}>
      {healthOk === null ? 'checking…' : healthOk ? 'api: up' : 'api: down'}
    </span>
    <span class="conn">{connection}</span>
  </header>

  <section class="panel">
    <div class="row">
      <button type="button" class="primary" onclick={createBin} disabled={creating}>
        {creating ? 'Creating…' : 'Create bin'}
      </button>
      {#if error}
        <span class="err">{error}</span>
      {/if}
    </div>

    {#if bin}
      <div class="row url-row">
        <code class="url">{bin.captureUrl ?? `http://localhost:8112/hook/${bin.slug}`}</code>
        <CopyButton value={bin.captureUrl ?? `http://localhost:8112/hook/${bin.slug}`} />
      </div>
      <p class="hint">
        Send any HTTP request to this URL; captures stream in live via SSE
        ({requests.length} captured).
      </p>
      <ul class="feed">
        {#each requests as r (r.id)}
          <li>
            <span class="method {r.method.toLowerCase()}">{r.method}</span>
            <code>{r.path}</code>
            <span class="meta">{r.sizeBytes} B · {r.receivedAt}</span>
          </li>
        {:else}
          <li class="empty">No captures yet.</li>
        {/each}
      </ul>
    {/if}
  </section>
</main>

<style>
  .shell {
    max-width: 1600px;
    margin: 0 auto;
    padding: 16px;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 16px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  h1 {
    font-size: 14px;
    font-weight: 600;
    margin: 0;
  }
  .health.up { color: var(--color-ok); }
  .health.down { color: var(--color-err); }
  .conn { color: var(--color-text-muted); }
  .panel { padding-top: 12px; }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
    flex-wrap: wrap;
  }
  button.primary {
    min-height: 44px;
    padding: 0 16px;
    background: var(--color-accent);
    color: #1e1e1e;
    border: none;
    border-radius: var(--radius-panel);
    font-family: var(--font-mono);
    cursor: pointer;
  }
  button.primary:disabled { opacity: 0.6; cursor: default; }
  .url {
    background: var(--color-panel);
    border: 1px solid var(--color-border-subtle);
    padding: 8px 10px;
    border-radius: var(--radius-panel);
    word-break: break-all;
    max-width: 100%;
  }
  .hint { color: var(--color-text-muted); }
  .err { color: var(--color-err); }
  .feed {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    background: var(--color-panel);
  }
  .feed li {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 0 10px;
    min-height: 32px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .feed li:last-child { border-bottom: none; }
  .feed li.empty { color: var(--color-text-faint); }
  .method { font-weight: 700; }
  .method.get { color: var(--color-method-get); }
  .method.post { color: var(--color-method-post); }
  .method.put { color: var(--color-method-put); }
  .method.delete { color: var(--color-method-delete); }
  .method.patch { color: var(--color-method-patch); }
  .meta { color: var(--color-text-faint); margin-left: auto; }
</style>
