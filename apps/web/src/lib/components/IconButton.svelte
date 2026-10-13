<script lang="ts">
  type Icon = 'copy' | 'trash' | 'refresh' | 'close' | 'play' | 'filter' | 'settings';

  let {
    icon,
    onClick,
    ariaLabel,
    disabled = false,
    active = false,
  }: {
    icon: Icon;
    onClick: () => void;
    ariaLabel: string;
    disabled?: boolean;
    active?: boolean;
  } = $props();

  // Minimal inline SVG glyph set (16x16 stroke paths).
  const paths: Record<Icon, string> = {
    copy: 'M5 5h8v8H5z M3 11V3h8',
    trash: 'M3 5h10 M6 5V3h4v2 M5 5l1 8h4l1-8',
    refresh: 'M13 8a5 5 0 1 1-1.5-3.5 M13 2v3h-3',
    close: 'M4 4l8 8 M12 4l-8 8',
    play: 'M5 3l8 5-8 5z',
    filter: 'M3 4h10 M5 8h6 M7 12h2',
    settings: 'M8 6a2 2 0 1 0 0 4 2 2 0 0 0 0-4z M8 2v2 M8 12v2 M2 8h2 M12 8h2',
  };
</script>

<button type="button" class="icon-btn" class:active {disabled} onclick={onClick} aria-label={ariaLabel} title={ariaLabel}>
  <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
    {#each paths[icon].split(' M') as seg, i}
      <path d={i === 0 ? seg : `M${seg}`} />
    {/each}
  </svg>
</button>

<style>
  /* Always ≥44×44 hit area per specs/02 */
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--spacing-touch);
    height: var(--spacing-touch);
    background: transparent;
    color: var(--color-text-muted);
    border: none;
    border-radius: var(--radius-panel);
    cursor: pointer;
  }
  .icon-btn:not(:disabled):hover {
    background: var(--color-elevated);
    color: var(--color-text);
  }
  .icon-btn.active {
    color: var(--color-accent);
  }
  .icon-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
