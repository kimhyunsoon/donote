<script lang="ts">
  import type { TableDoc } from '../lib/doc';
  import { fromRows } from '../lib/events';
  import { arrange } from '../lib/rows';
  import FilterField from '../parts/FilterField.svelte';
  import Icon from '../parts/Icon.svelte';
  import { calState } from '../stores/calendar.svelte';
  import { tableView } from '../stores/table-view.svelte';
  import CalendarView from './CalendarView.svelte';
  import Popover from './Popover.svelte';
  import TableGrid from './TableGrid.svelte';

  let { doc }: { doc: TableDoc } = $props();

  const view = $derived(tableView(doc.path));
  const columns = $derived(doc.data?.columns ?? []);
  const rows = $derived(arrange(doc.data?.rows ?? [], columns, view.sort, view.filters));
  const current = $derived(view.current(doc));
  const active = $derived(view.activeFilters(columns));
  const entries = $derived(current.kind === 'calendar' && doc.data ? fromRows(doc.path, doc.rev, { ...doc.data, rows }, current.date) : []);
</script>

<div class="doc">
  <div class="head">
    <h1>{doc.title}</h1>
    <span class="count">{rows.length}개</span>
    <Popover label="필터">
      {#snippet button()}<Icon name="filter" size={16} />{active > 0 ? `필터 ${active}` : '필터'}{/snippet}
      {#each columns as c (c.key)}<FilterField column={c} {view} />{/each}
      {#if active > 0}<button class="clear" onclick={() => view.clearFilters()}>필터 지우기</button>{/if}
    </Popover>
    {#if current.kind === 'table'}
      <Popover label="열">
        {#snippet button()}<Icon name="columns" size={16} />열{/snippet}
        {#each columns.slice(1) as c (c.key)}
          <label class="column">
            <input type="checkbox" checked={!view.hidden.includes(c.key)} onchange={() => view.toggleColumn(c.key)} />{c.label}
          </label>
        {/each}
      </Popover>
    {/if}
  </div>
  {#if current.kind === 'calendar'}
    <div class="rest"><CalendarView cal={calState(`${doc.path}#${current.date}`, entries)} {entries} table={doc} /></div>
  {:else}
    <TableGrid {doc} {rows} {view} filtered={active > 0} />
  {/if}
</div>

<style>
  .doc { height: 100%; display: flex; flex-direction: column; }
  .head { display: flex; align-items: center; gap: 6px; padding-bottom: 10px; flex-shrink: 0; }
  h1 { font-size: 1.6rem; font-weight: 700; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { flex: 1; padding-left: 4px; color: var(--text-sub); font-size: 0.9rem; white-space: nowrap; }
  .rest { flex: 1; min-height: 0; }
  .clear { min-height: 40px; font-weight: 600; }
  .column { display: flex; align-items: center; gap: 10px; min-height: 36px; }
  .column input { width: 17px; height: 17px; accent-color: var(--solid); }
  @media (pointer: coarse) {
    .clear, .column { min-height: 44px; }
  }
</style>
