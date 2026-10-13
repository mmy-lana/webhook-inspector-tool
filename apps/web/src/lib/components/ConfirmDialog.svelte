<script lang="ts">
  let {
    open,
    title,
    message,
    confirmLabel,
    danger = false,
    onConfirm,
    onCancel,
  }: {
    open: boolean;
    title: string;
    message: string;
    confirmLabel: string;
    danger?: boolean;
    onConfirm: () => void;
    onCancel: () => void;
  } = $props();

  function onKeydown(e: KeyboardEvent): void {
    if (!open) return;
    if (e.key === 'Escape') onCancel();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
  <div class="overlay" onclick={onCancel} role="presentation">
    <div
      class="dialog"
      role="alertdialog"
      aria-modal="true"
      aria-label={title}
      onclick={(e) => e.stopPropagation()}
    >
      <div class="title">{title}</div>
      <div class="message">{message}</div>
      <div class="actions">
        <button type="button" class="cancel" onclick={onCancel}>Cancel</button>
        <button type="button" class:danger class="confirm" onclick={onConfirm}>{confirmLabel}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.5);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
  }
  .dialog {
    background: var(--color-panel);
    border: 1px solid var(--color-border-strong);
    border-radius: var(--radius-panel);
    padding: 16px;
    width: min(420px, calc(100vw - 32px));
    font-family: var(--font-mono);
  }
  .title {
    font-size: 14px;
    margin-bottom: 8px;
  }
  .message {
    color: var(--color-text-muted);
    font-size: var(--text-code);
    margin-bottom: 16px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  button {
    min-height: var(--spacing-touch);
    padding: 0 16px;
    border-radius: var(--radius-panel);
    font-family: var(--font-mono);
    font-size: var(--text-code);
    cursor: pointer;
    background: var(--color-input);
    border: 1px solid var(--color-border-subtle);
    color: var(--color-text);
  }
  .confirm {
    background: var(--color-accent);
    border-color: var(--color-accent);
    color: #141414;
  }
  .confirm.danger {
    background: var(--color-err);
    border-color: var(--color-err);
    color: #141414;
  }
</style>
