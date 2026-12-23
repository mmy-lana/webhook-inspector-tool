<script lang="ts">
  import { initRouter, route } from './lib/router.svelte';
  import HomeView from './lib/components/HomeView.svelte';
  import BinWorkspace from './lib/components/BinWorkspace.svelte';
  import EmptyState from './lib/components/EmptyState.svelte';
  import ToastHost from './lib/components/ToastHost.svelte';
  import Button from './lib/components/Button.svelte';
  import { api } from './lib/api/client';
  import type { Bin } from '@webhook-inspector/shared';
  import { navigate } from './lib/router.svelte';

  let { children }: { children?: import('svelte').Snippet } = $props();

  initRouter();

  let loadedBin = $state<Bin | null>(null);
  let binError = $state<string | null>(null);
  let currentSlug = $state<string | null>(null);

  // Load the bin when the route changes to a bin slug.
  $effect(() => {
    const r = route.current;
    if (r.name !== 'bin') {
      loadedBin = null;
      binError = null;
      currentSlug = null;
      return;
    }
    if (currentSlug === r.slug && loadedBin) return;
    binError = null;
    currentSlug = r.slug;
    api
      .getBin(r.slug)
      .then((res) => (loadedBin = res.data))
      .catch((e) => (binError = e instanceof Error ? e.message : 'bin not found'));
  });

  function goHome(): void {
    navigate('/');
  }
</script>

<main class="shell">
  <svelte:boundary onerror={() => {}}>
    {#if route.current.name === 'home'}
      <header class="toolbar">
        <h1><a href="#/" class="brand">Webhook Inspector</a></h1>
      </header>
      <HomeView />
    {:else if route.current.name === 'bin' && loadedBin}
      <header class="toolbar slim">
        <h1><a href="#/" class="brand">Webhook Inspector</a></h1>
        <span class="crumb">/ {loadedBin.slug}</span>
      </header>
      <div class="workspace-area">
        <BinWorkspace
          bin={loadedBin}
          onBack={goHome}
          initialRequestId={route.current.requestId}
        />
      </div>
    {:else if route.current.name === 'bin' && binError}
      <EmptyState icon="∅" title="This bin no longer exists" hint={binError}>
        <Button text="Create a new bin" variant="primary" onClick={goHome} />
      </EmptyState>
    {:else if route.current.name === 'not-found'}
      <EmptyState icon="404" title="Page not found" hint="The route you followed does not exist.">
        <Button text="Go home" variant="primary" onClick={goHome} />
      </EmptyState>
    {:else}
      <EmptyState icon="…" title="Loading bin…" />
    {/if}
    {#snippet failed(error, reset)}
      <EmptyState
        icon="!"
        title="Something broke"
        hint={error instanceof Error ? error.message : String(error)}
      >
        <Button text="Retry" variant="primary" onClick={reset} />
      </EmptyState>
    {/snippet}
  </svelte:boundary>
  {#if children}{@render children()}{/if}
  <ToastHost />
</main>

<style>
  .shell {
    display: flex;
    flex-direction: column;
    height: 100vh;
    max-width: 1600px;
    margin: 0 auto;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .toolbar.slim { padding: 6px 12px; }
  h1 { font-size: 14px; font-weight: 600; margin: 0; }
  .brand { color: var(--color-text); text-decoration: none; }
  .brand:hover { color: var(--color-accent); }
  .crumb { color: var(--color-text-faint); font-family: var(--font-mono); font-size: 12px; }
  .workspace-area {
    flex: 1;
    min-height: 0;
    display: flex;
  }
</style>
