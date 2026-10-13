<script lang="ts">
  let {
    left,
    right,
    initialSplit = 0.45,
    minPanePx = 320,
  }: { left: import('svelte').Snippet; right: import('svelte').Snippet; initialSplit?: number; minPanePx?: number } = $props();

  let containerEl: HTMLElement | null = null;
  let containerWidth = $state(0);
  let split = $state(initialSplit);
  let dragging = $state(false);

  const canDrag = $derived(containerWidth >= 768);
  const leftPct = $derived(Math.min(85, Math.max(15, split * 100)));

  function measure(): void {
    // Breakpoint is viewport-based (specs/02 §3): 768px window width.
    containerWidth = window.innerWidth;
  }

  $effect(() => {
    measure();
    window.addEventListener('resize', measure);
    return () => window.removeEventListener('resize', measure);
  });

  function onPointerDown(e: PointerEvent): void {
    if (!canDrag) return;
    dragging = true;
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
  }
  function onPointerMove(e: PointerEvent): void {
    if (!dragging || containerWidth === 0) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    split = Math.min(0.85, Math.max(0.15, (e.clientX - rect.left) / rect.width));
  }
  function onPointerUp(): void {
    dragging = false;
  }
</script>

<div
  class="split"
  bind:this={containerEl}
  class:stacked={containerWidth < 768}
  class:dragging
  role="presentation"
>
  <div class="pane left" style={containerWidth >= 768 ? `width: ${leftPct}%` : ''}>
    {@render left()}
  </div>
  <div
    class="divider"
    role="separator"
    aria-orientation={containerWidth >= 768 ? 'vertical' : 'horizontal'}
    aria-label="Resize panes"
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
  ></div>
  <div class="pane right">{@render right()}</div>
</div>

<style>
  .split {
    display: flex;
    flex-direction: row;
    min-height: 0;
    flex: 1;
  }
  .split.stacked {
    flex-direction: column;
  }
  .pane {
    min-width: 0;
    overflow: auto;
  }
  .split:not(.stacked) .left {
    flex: 0 0 auto;
  }
  .split:not(.stacked) .right {
    flex: 1;
  }
  .divider {
    flex: 0 0 4px;
    background: var(--color-border-subtle);
    cursor: col-resize;
    touch-action: none;
  }
  .stacked .divider {
    cursor: row-resize;
    height: 4px;
    width: 100%;
  }
  .dragging {
    user-select: none;
  }
</style>
