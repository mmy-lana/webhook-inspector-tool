<script lang="ts">
  let {
    text,
    color = 'neutral',
    mono = false,
  }: { text: string; color?: 'neutral' | 'ok' | 'warn' | 'err' | 'accent'; mono?: boolean } = $props();
</script>

<span class="badge {color}" class:mono>{text}</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 8px;
    border-radius: 999px;
    font-size: 11px;
    border: 1px solid var(--color-border-subtle);
    background: var(--color-elevated);
    color: var(--color-text-muted);
    white-space: nowrap;
  }
  .badge.mono {
    font-family: var(--font-mono);
  }
  .ok { color: var(--color-ok); border-color: var(--color-ok); }
  .warn { color: var(--color-warn); border-color: var(--color-warn); }
  .err { color: var(--color-err); border-color: var(--color-err); }
  .accent { color: var(--color-accent); border-color: var(--color-accent); }
</style>
