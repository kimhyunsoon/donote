<script lang="ts">
  import type { Column } from '../lib/doc';
  import type { TableView } from '../stores/table-view.svelte';

  let { column, view }: { column: Column; view: TableView } = $props();

  const wanted = $derived(view.filters[column.key] ?? []);
  const options = $derived(
    column.type === 'check' ? ['예', '아니오'] : column.type === 'select' || column.type === 'multi' ? (column.options ?? []) : null,
  );
</script>

<div class="field">
  <span class="label">{column.label}</span>
  {#if options}
    <div class="options" role="group" aria-label={column.label}>
      {#each options as o (o)}
        <button class:on={wanted.includes(o)} aria-pressed={wanted.includes(o)} onclick={() => view.toggleOption(column.key, o)}>{o}</button>
      {/each}
    </div>
  {:else}
    <input
      type="text"
      value={wanted[0] ?? ''}
      placeholder="들어 있는 글자"
      aria-label={column.label}
      oninput={(e) => view.setFilter(column.key, [e.currentTarget.value])}
    />
  {/if}
</div>

<style>
  .field { padding: 8px 0; }
  .label { display: block; margin-bottom: 6px; font-size: 0.87rem; color: var(--text-sub); }
  .options { display: flex; flex-wrap: wrap; gap: 6px; }
  .options button { min-height: 34px; padding: 0 12px; border: 1px solid var(--border); border-radius: 17px; }
  .options .on { background: var(--solid); border-color: var(--solid); color: var(--on-solid); }
  input { width: 100%; height: 38px; padding: 0 10px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg); }
  @media (pointer: coarse), (max-width: 1023.98px) {
    .options button { min-height: 44px; padding: 0 16px; border-radius: 22px; }
    input { height: 44px; }
  }
</style>
