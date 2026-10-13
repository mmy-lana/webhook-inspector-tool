<script lang="ts">
  let { value, label = 'Copy', compact = false }: { value: string; label?: string; compact?: boolean } = $props();

  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function copy(): Promise<void> {
    try {
      if (navigator.clipboard && window.isSecureContext) {
        await navigator.clipboard.writeText(value);
      } else {
        const ta = document.createElement('textarea');
        ta.value = value;
        ta.style.position = 'fixed';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.select();
        document.execCommand('copy');
        ta.remove();
      }
      copied = true;
      clearTimeout(timer);
      timer = setTimeout(() => (copied = false), 1500);
    } catch {
      // clipboard unavailable — no-op
    }
  }
</script>

<button
  type="button"
  class="copy-btn"
  class:compact
  class:copied
  onclick={copy}
  aria-label={copied ? 'Copied' : label}
  title={value}
>
  {copied ? 'Copied' : label}
</button>

<style>
  .copy-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 32px;
    min-width: 44px;
    padding: 0 10px;
    background: var(--color-input);
    color: var(--color-text);
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
    font-family: var(--font-mono);
    font-size: var(--text-code);
    cursor: pointer;
  }
  .copy-btn:hover {
    background: var(--color-elevated);
    border-color: var(--color-border-strong);
  }
  .copy-btn.compact {
    min-height: 24px;
    padding: 0 6px;
  }
  .copied {
    color: var(--color-ok);
    border-color: var(--color-ok);
  }
</style>
