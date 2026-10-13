<script lang="ts">
  let { size = 16 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" class="spinner" aria-label="Loading" role="status">
  <circle cx="8" cy="8" r="6" fill="none" stroke="var(--color-border-strong)" stroke-width="2" />
  <path d="M8 2a6 6 0 0 1 6 6" fill="none" stroke="var(--color-accent)" stroke-width="2" stroke-linecap="round" />
</svg>

<style>
  .spinner {
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
