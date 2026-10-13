<script lang="ts">
  import { toasts, dismissToast } from '../stores/app.svelte';
</script>

{#if toasts.items.length > 0}
  <div class="toast-host" aria-live="polite">
    {#each toasts.items as t (t.id)}
      <div class="toast {t.kind}">
        <span class="msg">{t.message}</span>
        <button type="button" aria-label="Dismiss" onclick={() => dismissToast(t.id)}>×</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  .toast-host {
    position: fixed;
    bottom: 16px;
    right: 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 100;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 10px;
    background: var(--color-input);
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-panel);
    padding: 8px 12px;
    min-width: 220px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
    color: var(--color-text);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.4);
  }
  .toast.ok { border-color: var(--color-ok); }
  .toast.err { border-color: var(--color-err); }
  .toast.warn { border-color: var(--color-warn); }
  button {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    font-size: 14px;
    min-width: 24px;
    min-height: 24px;
  }
</style>
