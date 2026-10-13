<script lang="ts">
  type Variant = 'primary' | 'ghost' | 'danger';
  type Size = 'sm' | 'md' | 'touch';

  let {
    text,
    onClick,
    variant = 'ghost',
    size = 'md',
    disabled = false,
    type = 'button',
    ariaLabel,
  }: {
    text: string;
    onClick: () => void;
    variant?: Variant;
    size?: Size;
    disabled?: boolean;
    type?: 'button' | 'submit';
    ariaLabel?: string;
  } = $props();
</script>

<button {type} class="{variant} {size}" {disabled} onclick={onClick} aria-label={ariaLabel ?? text}>
  {text}
</button>

<style>
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
    border-radius: var(--radius-panel);
    border: 1px solid var(--color-border-subtle);
    background: var(--color-input);
    color: var(--color-text);
    cursor: pointer;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:not(:disabled):hover {
    background: var(--color-elevated);
    border-color: var(--color-border-strong);
  }
  .primary {
    background: var(--color-accent);
    border-color: var(--color-accent);
    color: #141414;
  }
  .primary:not(:disabled):hover {
    background: color-mix(in srgb, var(--color-accent) 80%, white);
  }
  .ghost {
    background: transparent;
  }
  .danger {
    color: var(--color-err);
    border-color: var(--color-err);
    background: transparent;
  }
  .danger:not(:disabled):hover {
    background: color-mix(in srgb, var(--color-err) 15%, transparent);
  }
  .sm {
    min-height: 24px;
    min-width: 44px;
    padding: 0 8px;
  }
  .md {
    min-height: 32px;
    min-width: 44px;
    padding: 0 12px;
  }
  .touch {
    min-height: var(--spacing-touch);
    min-width: var(--spacing-touch);
    padding: 0 16px;
  }
</style>
