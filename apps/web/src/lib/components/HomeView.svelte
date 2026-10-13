<script lang="ts">
  import { api } from '../api/client';
  import type { Bin } from '@webhook-inspector/shared';
  import { navigate } from '../router.svelte';
  import { pushToast } from '../stores/app.svelte';
  import Button from './Button.svelte';
  import EmptyState from './EmptyState.svelte';
  import Badge from './Badge.svelte';
  import Spinner from './Spinner.svelte';
  import { relativeTime } from '../highlight';

  let { onOpened }: { onOpened?: (bin: Bin) => void } = $props();

  let bins = $state<Bin[]>([]);
  let loading = $state(true);
  let creating = $state(false);
  let now = $state(Date.now());

  async function load(): Promise<void> {
    loading = true;
    try {
      const res = await api.listBins();
      bins = res.data;
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'failed to load bins');
    } finally {
      loading = false;
    }
  }

  async function createBin(): Promise<void> {
    creating = true;
    try {
      const res = await api.createBin({});
      pushToast('ok', 'bin created');
      onOpened?.(res.data);
      navigate(`/bin/${res.data.slug}`);
    } catch (e) {
      pushToast('err', e instanceof Error ? e.message : 'failed to create bin');
    } finally {
      creating = false;
    }
  }

  function ttlLeft(bin: Bin): string {
    const activity = bin.lastActivityAt ?? bin.createdAt;
    const end = new Date(activity).getTime() + bin.ttlSeconds * 1000;
    const left = end - now;
    if (left <= 0) return 'expired';
    const h = Math.floor(left / 3600000);
    const m = Math.floor((left % 3600000) / 60000);
    return h > 0 ? `${h}h ${m}m left` : `${m}m left`;
  }

  const totalCaptures = $derived(bins.reduce((a, b) => a + b.requestCount, 0));
  const activeBins = $derived(bins.filter((b) => ttlLeft(b) !== 'expired').length);

  const timer = setInterval(() => (now = Date.now()), 30_000);
  $effect(() => () => clearInterval(timer));
  $effect(() => {
    void load();
  });
</script>

<section class="home">
  <div class="head">
    <div class="telemetry">
      <div class="card"><span class="num">{bins.length}</span><span class="lbl">bins</span></div>
      <div class="card"><span class="num">{activeBins}</span><span class="lbl">active</span></div>
      <div class="card"><span class="num">{totalCaptures}</span><span class="lbl">captures</span></div>
    </div>
    <Button text={creating ? 'Creating…' : '+ Create bin'} variant="primary" size="touch" onClick={createBin} disabled={creating} />
  </div>

  {#if loading}
    <div class="loading"><Spinner /> loading bins…</div>
  {:else if bins.length === 0}
    <EmptyState
      icon="⇄"
      title="No bins yet"
      hint="Create a short-lived webhook bin and point third-party services at it."
    />
  {:else}
    <div class="bin-list" role="list">
      {#each bins as bin (bin.id)}
        <button type="button" role="listitem" class="bin-row" onclick={() => navigate(`/bin/${bin.slug}`)}>
          <code class="slug">/hook/{bin.slug}</code>
          <span class="meta">
            <Badge text={`${bin.requestCount} captures`} mono />
            {#if bin.isLocked}<Badge text="locked" color="err" />{/if}
            <span class="time">last activity {bin.lastActivityAt ? relativeTime(bin.lastActivityAt, new Date(now)) : 'never'}</span>
            <span class="ttl">{ttlLeft(bin)}</span>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  .home {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 16px;
    max-width: 1600px;
    margin: 0 auto;
    width: 100%;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .telemetry {
    display: flex;
    gap: 10px;
  }
  .card {
    display: flex;
    flex-direction: column;
    align-items: center;
    background: var(--color-panel);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    padding: 8px 18px;
    min-width: 90px;
  }
  .num { font-size: 18px; font-family: var(--font-mono); }
  .lbl { color: var(--color-text-faint); font-size: 11px; font-family: var(--font-ui); }
  .loading { color: var(--color-text-faint); display: flex; gap: 8px; align-items: center; font-family: var(--font-mono); }
  .bin-list { display: flex; flex-direction: column; border: 1px solid var(--color-border-subtle); border-radius: var(--radius-panel); background: var(--color-panel); }
  .bin-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
    align-items: flex-start;
    padding: 10px 12px;
    min-height: 44px;
    background: transparent;
    border: none;
    border-bottom: 1px solid var(--color-border-subtle);
    cursor: pointer;
    font-family: var(--font-mono);
    color: var(--color-text);
    text-align: left;
  }
  .bin-row:last-child { border-bottom: none; }
  .bin-row:hover { background: var(--color-elevated); }
  .slug { color: var(--color-accent); }
  .meta { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; }
  .time, .ttl { color: var(--color-text-faint); font-size: 11px; }
</style>
