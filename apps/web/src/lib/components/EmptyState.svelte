<script lang="ts">
  let {
    icon = '◎',
    title,
    hint,
    children,
  }: { icon?: string; title: string; hint?: string; children?: import('svelte').Snippet } = $props();
</script>

<div class="empty-state">
  <div class="glyph" aria-hidden="true">{icon}</div>
  <div class="title">{title}</div>
  {#if hint}<div class="hint">{hint}</div>{/if}
  {@render children?.()}
</div>

<style>
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 48px 16px;
    text-align: center;
    font-family: var(--font-ui);
  }
  .glyph {
    font-size: 32px;
    color: var(--color-text-faint);
  }
  .title {
    color: var(--color-text-muted);
    font-size: 14px;
  }
  .hint {
    color: var(--color-text-faint);
    font-size: 12px;
    max-width: 420px;
  }
</style>
