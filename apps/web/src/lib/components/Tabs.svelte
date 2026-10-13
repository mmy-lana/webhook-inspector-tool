<script lang="ts">
  let {
    tabs,
    active,
    onChange,
  }: {
    tabs: { id: string; label: string; badge?: number | string }[];
    active: string;
    onChange: (id: string) => void;
  } = $props();
</script>

<div class="tabs" role="tablist">
  {#each tabs as t (t.id)}
    <button
      type="button"
      role="tab"
      aria-selected={active === t.id}
      class="tab"
      class:active={active === t.id}
      onclick={() => onChange(t.id)}
    >
      {t.label}
      {#if t.badge !== undefined}
        <span class="badge">{t.badge}</span>
      {/if}
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    gap: 2px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: var(--spacing-touch);
    padding: 0 12px;
    background: transparent;
    border: none;
    border-bottom: 2px solid transparent;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-code);
    cursor: pointer;
  }
  .tab:hover { color: var(--color-text); }
  .tab.active {
    color: var(--color-text);
    border-bottom-color: var(--color-accent);
  }
  .badge {
    background: var(--color-input);
    border-radius: 999px;
    font-size: 10px;
    padding: 0 6px;
  }
</style>
