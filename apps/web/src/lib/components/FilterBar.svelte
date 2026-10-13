<script lang="ts">
  let {
    methods,
    onMethodsChange,
    query,
    onQueryChange,
    total,
    visible,
  }: {
    methods: string[];
    onMethodsChange: (m: string[]) => void;
    query: string;
    onQueryChange: (q: string) => void;
    total: number;
    visible: number;
  } = $props();

  const ALL = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE'];
  let open = $state(false);

  function toggleMethod(m: string): void {
    if (methods.includes(m)) onMethodsChange(methods.filter((x) => x !== m));
    else onMethodsChange([...methods, m]);
  }
</script>

<div class="filter-bar">
  <button type="button" class="disclosure" aria-expanded={open} onclick={() => (open = !open)}>
    Filter ({visible}/{total})
  </button>
  {#if open}
    <div class="controls">
      {#each ALL as m (m)}
        <label class="method-check">
          <input
            type="checkbox"
            checked={methods.includes(m)}
            onchange={() => toggleMethod(m)}
          />
          {m}
        </label>
      {/each}
      <input
        type="search"
        placeholder="Search path / headers…"
        value={query}
        oninput={(e) => onQueryChange((e.currentTarget as HTMLInputElement).value)}
        aria-label="Search requests"
      />
    </div>
  {/if}
</div>

<style>
  .filter-bar {
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .disclosure {
    display: flex;
    align-items: center;
    width: 100%;
    min-height: var(--spacing-touch);
    padding: 0 12px;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    font-size: var(--text-code);
    cursor: pointer;
  }
  .controls {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    padding: 6px 12px 10px;
    align-items: center;
  }
  .method-check {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--color-text-muted);
  }
  input[type='search'] {
    flex: 1;
    min-width: 160px;
    min-height: 32px;
    background: var(--color-input);
    border: 1px solid var(--color-border-subtle);
    color: var(--color-text);
    border-radius: var(--radius-panel);
    padding: 0 10px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
</style>
