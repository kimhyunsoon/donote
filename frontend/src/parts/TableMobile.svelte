<script lang="ts">
  import { labelOf, type Page, type Table, type TableBlock } from '../lib/page';
  import { chosen, filterCols, isFiltered, shownRows } from '../lib/table-view';
  import type { CellAt } from '../lib/table';
  import { tableLooks } from '../stores/table-looks.svelte';
  import Button from '../ui/Button.svelte';
  import Popover from '../ui/Popover.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import CalendarCards from './CalendarCards.svelte';
  import FilterMenu from './FilterMenu.svelte';
  import TableCards from './TableCards.svelte';

  interface Props {
    page: Page;
    block: TableBlock;
    table: Table;
    oncheck: ((at: CellAt, on: boolean) => void) | undefined;
  }
  let { page, block, table, oncheck }: Props = $props();

  // 보기는 이 화면에서만 바뀐다. 다른 곳에서 바꾸면 그것을 따른다
  let picked = $state<{ of: TableBlock['view']; view: TableBlock['view'] } | null>(null);
  let open = $state.raw<{ col: string; anchor: HTMLElement } | null>(null);

  const id = $derived(block.table);
  const look = $derived(tableLooks.get(id));
  const dated = $derived(table.cols.some((c) => c.t === 'datetime'));
  const view = $derived(dated ? (picked?.of === block.view ? picked.view : block.view) : 'table');
  const rows = $derived(shownRows(table, look, page));
  const filtered = $derived(isFiltered(table, look));
  const check = $derived(oncheck && ((row: string, col: string, on: boolean) => oncheck({ table: id, row, col }, on)));
</script>

{#if dated || filterCols(table).length > 0}
  <div class="bar">
    {#if dated}<Segmented label="보기" options={[{ value: 'table', label: '표' }, { value: 'calendar', label: '캘린더' }]} value={view} onchange={(v) => (picked = { of: block.view, view: v })} />{/if}
    <span class="grow"></span>
    {#each filterCols(table) as c (c.id)}
      {@const n = chosen(c, look).length}
      <Button variant="ghost" aria-haspopup="menu" aria-expanded={open?.col === c.id} onclick={(e) => (open = open?.col === c.id ? null : { col: c.id, anchor: e.currentTarget })}
        ><span class:used={n > 0}>{labelOf(c)} 필터{#if n > 0} <span class="num">{n}</span>{/if}</span></Button
      >
    {/each}
  </div>
{/if}
{#if view === 'calendar'}
  <CalendarCards {page} {table} {look} {rows} oncheck={check} />
{:else}
  <TableCards {page} {table} {rows} {filtered} oncheck={check} />
{/if}

{#if open}
  {@const col = table.cols.find((c) => c.id === open?.col)}
  {#if col}
    {#key col.id}
      <Popover label="{labelOf(col)} 필터" anchor={open.anchor} width={260} onclose={() => (open = null)}><FilterMenu table={id} {col} {look} onclose={() => (open = null)} /></Popover>
    {/key}
  {/if}
{/if}

<style>
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-bottom: 12px; font-size: var(--fs); }
  .bar :global(button.ghost) { padding: 0 10px; }
  .used { color: var(--ink); font-weight: 600; }
</style>
