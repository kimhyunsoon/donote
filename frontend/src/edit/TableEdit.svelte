<script lang="ts">
  import { tick } from 'svelte';
  import { fade } from '../lib/motion';
  import { COLUMN_TYPES } from '../lib/columns';
  import type { MenuItem } from '../lib/menu';
  import { labelOf, own, type Row, type TableBlock } from '../lib/page';
  import { chosen, filterCols, filteredCells, frozenRows, isFiltered, shownRows } from '../lib/table-view';
  import type { Editor } from '../stores/editor.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import { tableLooks } from '../stores/table-looks.svelte';
  import FilterMenu from '../parts/FilterMenu.svelte';
  import TableClashes from '../parts/TableClashes.svelte';
  import Button from '../ui/Button.svelte';
  import ColumnTypeMenu from '../ui/ColumnTypeMenu.svelte';
  import Menu from '../ui/Menu.svelte';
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
  let open = $state.raw<{ what: 'add' } | { what: 'filters' } | { what: 'filter'; col: string } | null>(null);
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
    // 필터를 고르는 메뉴에서 연 열의 필터도 같은 단추의 것이다
    const mine = (o: typeof open): string | null => (o === null ? null : o.what === 'add' ? 'add' : 'filter');
    const same = open !== null && (what.what === 'filter' ? open.what === 'filter' && open.col === what.col : mine(open) === mine(what));
    anchor = el;
    open = same ? null : what;
  }

  const cols = $derived(table ? filterCols(table) : []);
  /** 고른 필터 값의 수 */
  const used = $derived(cols.reduce((n, c) => n + chosen(c, look).length, 0));
  const filterItems = $derived<MenuItem[]>(
    cols.map((c) => {
      const n = chosen(c, look).length;
      return { id: c.id, label: labelOf(c), icon: COLUMN_TYPES[c.t].icon, end: n > 0 ? `${n}개` : undefined };
    }),
  );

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
      <!-- 캘린더는 날짜 열이 있어야 볼 수 있어 그 전에는 보기 고르기를 두지 않는다 -->
      {#if dated}<Segmented round label="보기" options={[{ value: 'table', label: '표' }, { value: 'calendar', label: '캘린더' }]} value={block.view} onchange={(v) => void show(v)} />{/if}
      <span class="grow"></span>
      {#if cols.length > 0}
        <!-- 필터를 줄 열이 하나면 바로 그 필터를 연다 -->
        <Button
          variant="ghost"
          icon="funnel"
          aria-label={used > 0 ? `필터 ${used}개` : '필터'}
          title="필터"
          aria-haspopup="menu"
          aria-expanded={open?.what === 'filters' || open?.what === 'filter'}
          onclick={(e) => toggle(cols.length === 1 && cols[0] ? { what: 'filter', col: cols[0].id } : { what: 'filters' }, e.currentTarget)}
          >{#if used > 0}<span class="num used">{used}</span>{/if}</Button
        >
      {/if}
      {#if block.view === 'table' || !dated}
        <Button variant="ghost" icon="columns-plus-right" aria-label="열 추가" title="열 추가" aria-haspopup="menu" aria-expanded={open?.what === 'add'} onclick={(e) => toggle({ what: 'add' }, e.currentTarget)} />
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
  {:else if open?.what === 'filters' && anchor}
    <Popover label="필터" {anchor} width={240} onclose={() => (open = null)}>
      <Menu label="필터할 열" cap="필터" focus items={filterItems} onpick={(col) => (open = { what: 'filter', col })} onclose={() => (open = null)} />
    </Popover>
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
  .used { margin-left: -4px; color: var(--ink); font-weight: 600; }
</style>
