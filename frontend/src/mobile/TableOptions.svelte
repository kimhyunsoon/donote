<script lang="ts">
  import type { Column } from '../lib/doc';
  import FilterField from '../parts/FilterField.svelte';
  import type { TableView } from '../stores/table-view.svelte';
  import Sheet from './Sheet.svelte';

  interface Props {
    columns: Column[];
    view: TableView;
    onclosed: () => void;
  }
  let { columns, view, onclosed }: Props = $props();

  function sortBy(key: string): void {
    view.setSort(key === '' ? null : { key, desc: view.sort?.desc ?? false });
  }
</script>

<Sheet title="정렬과 필터" {onclosed}>
  <h3>정렬</h3>
  <div class="sort">
    <select aria-label="정렬할 열" value={view.sort?.key ?? ''} onchange={(e) => sortBy(e.currentTarget.value)}>
      <option value="">원래 순서</option>
      {#each columns as c (c.key)}<option value={c.key}>{c.label}</option>{/each}
    </select>
    {#if view.sort}
      {@const sort = view.sort}
      <button class="btn-line" onclick={() => view.setSort({ ...sort, desc: !sort.desc })}>{sort.desc ? '내림차순' : '오름차순'}</button>
    {/if}
  </div>
  <div class="title">
    <h3>필터</h3>
    {#if view.activeFilters(columns) > 0}<button onclick={() => view.clearFilters()}>지우기</button>{/if}
  </div>
  {#each columns as c (c.key)}<FilterField column={c} {view} />{/each}
  <h3>카드에 보일 열</h3>
  {#each columns.slice(1) as c (c.key)}
    <label>
      <input type="checkbox" checked={!view.hidden.includes(c.key)} onchange={() => view.toggleColumn(c.key)} />{c.label}
    </label>
  {/each}
</Sheet>

<style>
  h3 { margin: 12px 0 4px; font-size: 1rem; }
  .sort { display: flex; gap: 8px; }
  select { flex: 1; min-width: 0; height: 44px; padding: 0 10px; border: 1px solid var(--border); border-radius: 8px; background: var(--bg); color: inherit; font: inherit; font-size: 16px; }
  .title { display: flex; align-items: center; justify-content: space-between; min-height: 48px; }
  .title button { min-height: 44px; padding: 0 12px; font-weight: 600; }
  label { display: flex; align-items: center; gap: 12px; min-height: 44px; }
  input { width: 20px; height: 20px; accent-color: var(--solid); }
</style>
