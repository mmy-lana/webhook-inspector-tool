<script lang="ts">
  let {
    headers,
    filterable = false,
    maxHeight = '40vh',
  }: { headers: Record<string, string>; filterable?: boolean; maxHeight?: string } = $props();

  let filter = $state('');
  const entries = $derived(
    Object.entries(headers).filter(
      ([k, v]) =>
        !filter || k.toLowerCase().includes(filter.toLowerCase()) || v.toLowerCase().includes(filter.toLowerCase()),
    ),
  );
</script>

<div class="header-table">
  {#if filterable}
    <input
      type="search"
      class="filter"
      placeholder="Filter headers…"
      bind:value={filter}
      aria-label="Filter headers"
    />
  {/if}
  <div class="scroll" style="max-height: {maxHeight}">
    <table>
      <thead>
        <tr><th>Name</th><th>Value</th></tr>
      </thead>
      <tbody>
        {#each entries as [name, value] (name + value)}
          <tr>
            <td class="name">{name}</td>
            <td class="value">{value}</td>
          </tr>
        {:else}
          <tr><td colspan="2" class="none">No matching headers</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
</div>

<style>
  .header-table {
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
  .filter {
    width: 100%;
    margin-bottom: 6px;
    min-height: 32px;
    background: var(--color-input);
    border: 1px solid var(--color-border-subtle);
    color: var(--color-text);
    border-radius: var(--radius-panel);
    padding: 0 10px;
    font-family: var(--font-mono);
    font-size: var(--text-code);
  }
  .scroll {
    overflow: auto;
    border: 1px solid var(--color-border-subtle);
    border-radius: var(--radius-panel);
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 3px 8px;
    border-bottom: 1px solid var(--color-border-subtle);
    vertical-align: top;
  }
  thead th {
    position: sticky;
    top: 0;
    background: var(--color-elevated);
    color: var(--color-text-muted);
    z-index: 1;
  }
  td.name {
    color: var(--color-syn-key);
    white-space: nowrap;
    min-width: 140px;
  }
  td.value {
    word-break: break-all;
  }
  .none {
    color: var(--color-text-faint);
  }
</style>
