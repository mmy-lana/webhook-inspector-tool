<script lang="ts">
  let { label, children }: { label: string; children?: import('svelte').Snippet } = $props();
  let visible = $state(false);
</script>

<span
  class="tooltip-anchor"
  onpointerenter={() => (visible = true)}
  onpointerleave={() => (visible = false)}
  onfocus={() => (visible = true)}
  onblur={() => (visible = false)}
  aria-describedby={visible ? 'tooltip-bubble' : undefined}
>
  {@render children?.()}
  {#if visible}
    <span id="tooltip-bubble" class="bubble" role="tooltip">{label}</span>
  {/if}
</span>

<style>
  .tooltip-anchor {
    position: relative;
    display: inline-flex;
  }
  .bubble {
    position: absolute;
    bottom: calc(100% + 4px);
    left: 50%;
    transform: translateX(-50%);
    background: var(--color-input);
    border: 1px solid var(--color-border-strong);
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: 11px;
    padding: 3px 8px;
    border-radius: var(--radius-panel);
    white-space: nowrap;
    z-index: 30;
    pointer-events: none;
  }
</style>
