<script lang="ts">
  import { api } from './lib/api/client';
  import type { Bin } from '@webhook-inspector/shared';
  import BinWorkspace from './lib/components/BinWorkspace.svelte';
  import CopyButton from './lib/components/CopyButton.svelte';
  import ToastHost from './lib/components/ToastHost.svelte';
  import EmptyState from './lib/components/EmptyState.svelte';
  import { pushToast } from './lib/stores/app.svelte';
  import { SseClient } from './lib/sse/client';
  import { feed } from './lib/stores/app.svelte';

  let bin = $state<Bin | null>(null);
  let creating = $state(false);
  let healthOk = $state<boolean | null>(null);

  async function checkHealth(): Promise<void> {
    try {
      const res = await api.health();
      healthOk = res.data.ok;
    } catch {
      healthOk = false;
    }
  }

  async function createBin(): Promise<void> {
    creating = true;
    try {
      const res = await api.createBin({});
      bin = res.data;
      pushToast('ok', 'bin created');
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'failed to create bin');
    } finally {
      creating = false;
    }
  }

  $effect(() => {
    void checkHealth();
  });
</script>

<main class="shell">
  {#if bin}
    <BinWorkspace bin={bin} onBack={() => { bin = null; feed.connection = 'connecting'; }} />
  {:else}
    <header class="toolbar">
      <h1>Webhook Inspector</h1>
      <span class="health" class:up={healthOk === true} class:down={healthOk === false}>
        {healthOk === null ? 'checking…' : healthOk ? 'api: up' : 'api: down'}
      </span>
    </header>
    <section class="home">
      <button type="button" class="primary" onclick={createBin} disabled={creating}>
        {creating ? 'Creating…' : 'Create bin'}
      </button>
      <EmptyState
        icon="⇄"
        title="Create a short-lived webhook bin"
        hint="Bins live for 24h, capture up to 500 requests, and stream every hit to this console over SSE."
      />
    </section>
  {/if}
  <ToastHost />
</main>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100vh;
    max-width: 1600px;
    margin: 0 auto;
    padding: 0 0 0;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  h1 {
    font-size: 14px;
    font-weight: 600;
    margin: 0;
  }
  .health.up { color: var(--color-ok); }
  .health.down { color: var(--color-err); }
  .home {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding-top: 10vh;
  }
  button.primary {
    min-height: 44px;
    padding: 0 20px;
    background: var(--color-accent);
    color: #141414;
    border: none;
    border-radius: var(--radius-panel);
    font-family: var(--font-mono);
    cursor: pointer;
  }
  button.primary:disabled { opacity: 0.6; cursor: default; }
</style>
