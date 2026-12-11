<script lang="ts">
  import type { Snippet } from 'svelte';

  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div class="row">
  <span class="label">{label}</span>
  <div class="value">{@render children()}</div>
</div>

<style>
  .row { display: flex; align-items: center; justify-content: space-between; gap: 6px 16px; min-height: 54px; padding: 6px 0; }
  .row + :global(.row) { border-top: 1px solid var(--line); }
  .label { flex-shrink: 0; font-weight: 500; }
  .value { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 4px 12px; min-width: 0; text-align: right; color: var(--sub); }
</style>
