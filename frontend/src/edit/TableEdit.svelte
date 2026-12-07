<script lang="ts">
  import { tick } from 'svelte';
  import { fade } from '../lib/motion';
  import { labelOf, own, type Row, type TableBlock } from '../lib/page';
  import { chosen, filterCols, filteredCells, frozenRows, isFiltered, shownRows } from '../lib/table-view';
  import type { Editor } from '../stores/editor.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import { tableLooks } from '../stores/table-looks.svelte';
  import FilterMenu from '../parts/FilterMenu.svelte';
  import TableClashes from '../parts/TableClashes.svelte';
  import Button from '../ui/Button.svelte';
  import ColumnTypeMenu from '../ui/ColumnTypeMenu.svelte';
  import Popover from '../ui/Popover.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import CalendarEdit from './CalendarEdit.svelte';
  import CalendarList from './CalendarList.svelte';
  import TableGrid from './TableGrid.svelte';

  interface Props {
    editor: Editor;
    block: TableBlock;
    onleave: (by: -1 | 0 | 1) => void;
    onundo: (e: KeyboardEvent) => boolean;
  }
  let { editor, block, onleave, onundo }: Props = $props();

  let grid: TableGrid | undefined = $state();
  let calendar: CalendarEdit | undefined = $state();
  let bar: HTMLElement | undefined = $state();
  let open = $state.raw<{ what: 'add' } | { what: 'filter'; col: string } | null>(null);
  let anchor = $state.raw<HTMLElement | undefined>(undefined);
  /** 고치는 동안 붙들어 둔 순서 */
  let frozen = $state.raw<{ order: string[]; known: Set<string> } | null>(null);
  /** 필터에 걸려도 보이는 새 행. 필터를 바꾸면 새 행도 필터를 따른다 */
  let pinned = $state.raw<{ filters: string; rows: ReadonlySet<string> }>({ filters: '', rows: new Set() });

  const id = $derived(block.table);
  const table = $derived(own(editor.tables, id));
  const look = $derived(tableLooks.get(id));
  const filters = $derived(JSON.stringify(look.filters));
  const live = $derived(table ? shownRows(table, look, editor.page, pinned.filters === filters ? pinned.rows : undefined) : []);
  const rows = $derived<Row[]>(table && frozen ? frozenRows(table, frozen.order, frozen.known) : live);
  const dated = $derived(table?.cols.some((c) => c.t === 'datetime') ?? false);

  // 고치던 칸이 함께 사라지면 순서를 놓는다
  let editing = 0;
  function onediting(on: boolean): void {
    editing = Math.max(0, editing + (on ? 1 : -1));
    if (editing > 0 && !frozen) frozen = { order: live.map((r) => r.id), known: new Set(table?.rows.map((r) => r.id)) };
    else if (editing === 0) frozen = null;
  }

  function add(after: string | null, cells: Omit<Row, 'id'> = {}): string | null {
    if (!table) return null;
    const row = editor.addRow(id, after, { ...filteredCells(table, look), ...cells });
    if (row !== null && isFiltered(table, look)) pinned = { filters, rows: new Set([...(pinned.filters === filters ? pinned.rows : []), row]) };
    return row;
  }

  export function focusCell(row: string, col: string): void {
    if (grid) grid.focusCell(row, col);
    else calendar?.focusRow(row);
  }

  /** 표 안으로 들어간다 */
  export function enter(): void {
    if (grid) grid.focusFirst();
    else calendar?.focusFirst();
  }

  async function show(view: TableBlock['view']): Promise<void> {
    editor.setView(block.id, view);
    await tick();
    bar?.querySelector<HTMLElement>('[role=radio][aria-checked=true]')?.focus({ preventScroll: true });
  }

  function toggle(what: NonNullable<typeof open>, el: HTMLElement): void {
    const same = open?.what === what.what && (what.what === 'add' || (open.what === 'filter' && open.col === what.col));
    anchor = el;
    open = same ? null : what;
  }

  async function addCol(type: Parameters<Editor['addCol']>[2]): Promise<void> {
    open = null;
    const col = editor.addCol(id, table?.cols.at(-1)?.id ?? null, type);
    await tick();
    if (col !== null) bar?.parentElement?.querySelector<HTMLElement>(`th[data-col="${col}"]`)?.focus();
  }
</script>

{#if !table}
  <p class="sub none">형식이 맞지 않아 열 수 없는 표예요.</p>
{:else}
  <div class="table">
    <div class="bar" bind:this={bar}>
      <Segmented round label="보기" options={[{ value: 'table', label: '표' }, { value: 'calendar', label: '캘린더', disabled: !dated }]} value={block.view} onchange={(v) => void show(v)} />
      <span class="grow"></span>
      {#each filterCols(table) as c (c.id)}
        {@const n = chosen(c, look).length}
        <Button variant="ghost" aria-haspopup="menu" aria-expanded={open?.what === 'filter' && open.col === c.id} onclick={(e) => toggle({ what: 'filter', col: c.id }, e.currentTarget)}
          ><span class:used={n > 0}>{labelOf(c)} 필터{#if n > 0} <span class="num">{n}</span>{/if}</span></Button
        >
      {/each}
      {#if block.view === 'table'}
        <Button variant="ghost" aria-haspopup="menu" aria-expanded={open?.what === 'add'} onclick={(e) => toggle({ what: 'add' }, e.currentTarget)}>열 추가</Button>
      {/if}
    </div>
    <TableClashes {editor} table={id} />
    {#if block.view === 'calendar' && dated && !viewport.desktop}
      <div in:fade><CalendarList {editor} block={block.id} {id} {table} {look} {rows} onadd={(cells) => add(table.rows.at(-1)?.id ?? null, cells)} {onundo} /></div>
    {:else if block.view === 'calendar' && dated}
      <div in:fade><CalendarEdit bind:this={calendar} {editor} block={block.id} {id} {table} {look} {rows} onadd={(cells) => add(table.rows.at(-1)?.id ?? null, cells)} {onleave} {onundo} /></div>
    {:else}
      <div in:fade><TableGrid bind:this={grid} {editor} block={block.id} {id} {table} {look} {rows} onadd={add} {onediting} {onleave} {onundo} /></div>
    {/if}
  </div>
  {#if open?.what === 'filter' && anchor}
    {@const col = table.cols.find((c) => open?.what === 'filter' && c.id === open.col)}
    {#if col}
      {#key col.id}
        <Popover label="{labelOf(col)} 필터" {anchor} width={260} onclose={() => (open = null)}><FilterMenu table={id} {col} {look} onclose={() => (open = null)} /></Popover>
      {/key}
    {/if}
  {:else if open?.what === 'add' && anchor}
    <Popover label="열 종류" {anchor} width={240} onclose={() => (open = null)}>
      <ColumnTypeMenu focus used={table.cols.map((c) => c.name)} onpick={(t) => void addCol(t)} onclose={() => (open = null)} />
    </Popover>
  {/if}
{/if}

<style>
  .table { padding: 10px 0 14px; }
  .none { padding: 10px 0 14px; }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-bottom: 10px; font-size: var(--fs); }
  .used { color: var(--ink); font-weight: 600; }
</style>
