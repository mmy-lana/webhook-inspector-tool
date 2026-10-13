<script lang="ts">
  let { status }: { status: number | null } = $props();
  const cls = $derived(
    status === null
      ? 'err'
      : status < 300
        ? 'ok'
        : status < 400
          ? 'redirect'
          : status < 500
            ? 'warn'
            : 'err',
  );
  const text = $derived(status === null ? 'ERR' : String(status));
</script>

<span class="status {cls}">{text}</span>

<style>
  .status {
    display: inline-flex;
    min-width: 34px;
    justify-content: center;
    font-family: var(--font-mono);
    font-size: var(--text-row);
    font-weight: 700;
  }
  .ok { color: var(--color-ok); }
  .redirect { color: var(--color-accent); }
  .warn { color: var(--color-warn); }
  .err { color: var(--color-err); }
</style>
