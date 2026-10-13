<script lang="ts">
  import type { ConnectionState } from '../sse/client';

  let { state, onRetry }: { state: ConnectionState; onRetry?: () => void } = $props();
</script>

{#if state !== 'live'}
  <div class="banner {state}" role="status">
    {#if state === 'connecting'}
      <span class="dot"></span> connecting…
    {:else}
      <span class="dot"></span> connection lost, retrying…
      {#if onRetry}
        <button type="button" onclick={onRetry}>retry now</button>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 12px;
    min-height: 28px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .connecting {
    color: var(--color-warn);
  }
  .offline {
    color: var(--color-err);
    background: color-mix(in srgb, var(--color-err) 8%, transparent);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: currentColor;
    animation: pulse 1.2s ease-in-out infinite;
  }
  button {
    background: transparent;
    border: 1px solid currentColor;
    color: inherit;
    font: inherit;
    border-radius: var(--radius-panel);
    padding: 0 8px;
    cursor: pointer;
    min-height: 24px;
  }
  @keyframes pulse {
    50% { opacity: 0.3; }
  }
</style>
