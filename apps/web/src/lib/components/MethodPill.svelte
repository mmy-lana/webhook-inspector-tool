<script lang="ts">
  let { method }: { method: string } = $props();
  const known = ['GET', 'POST', 'PUT', 'DELETE', 'PATCH'];
  const cls = $derived(known.includes(method.toUpperCase()) ? method.toLowerCase() : 'other');
</script>

<span class="pill {cls}">{method.toUpperCase()}</span>

<style>
  .pill {
    display: inline-flex;
    justify-content: center;
    min-width: 52px;
    padding: 1px 6px;
    font-family: var(--font-mono);
    font-size: var(--text-row);
    font-weight: 700;
    border-radius: 3px;
    background: color-mix(in srgb, currentColor 15%, transparent);
  }
  .get { color: var(--color-method-get); }
  .post { color: var(--color-method-post); }
  .put { color: var(--color-method-put); }
  .delete { color: var(--color-method-delete); }
  .patch { color: var(--color-method-patch); }
  .other { color: var(--color-text-muted); }
</style>
