<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { COLUMN_TYPES, type ColumnType } from '../lib/columns';
  import { hold, type Press } from '../lib/hold';
  import type { MenuItem } from '../lib/menu';
  import { fade, flip, settledTop } from '../lib/motion';
  import { labelOf, money, own, sumOf, type CellValue, type Column, type Row, type Table } from '../lib/page';
  import { cellKey } from '../lib/table';
  import { filterCount, isFiltered, type TableLook } from '../lib/table-view';
  import { confirm } from '../stores/confirm.svelte';
  import { mayRemoveRow, pagesNote } from './cell-pages';
  import { lit } from '../stores/lit.svelte';
  import type { Editor } from '../stores/editor.svelte';
  import { tableLooks } from '../stores/table-looks.svelte';
  import { toast } from '../stores/toast.svelte';
  import Button from '../ui/Button.svelte';
  import ColumnMenu from '../ui/ColumnMenu.svelte';
  import ColumnTypeMenu from '../ui/ColumnTypeMenu.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import Cell from './Cell.svelte';
  import { dragBlock } from './drag';
  import { dragCol } from './drag-col';
  import FilterMenu from '../parts/FilterMenu.svelte';
  import KindList from './KindList.svelte';

  interface Props {
    editor: Editor;
    block: string;
    id: string;
    table: Table;
    look: TableLook;
    /** 화면에 보이는 행 */
    rows: readonly Row[];
    /** 이 행 다음에 새 행을 넣고 그 id 를 준다 */
    onadd: (after: string | null) => string | null;
    onediting: (on: boolean) => void;
    /** 위나 아래 블럭으로. 0 은 표 블럭 */
    onleave: (by: -1 | 0 | 1) => void;
    onundo: (e: KeyboardEvent) => boolean;
  }
  let { editor, block, id, table, look, rows, onadd, onediting, onleave, onundo }: Props = $props();

  let cells: Record<string, Cell | undefined> = $state({});
  let wrap: HTMLElement | undefined = $state();
  let body: HTMLElement | undefined = $state();
  let head: HTMLElement | undefined = $state();
  let adder: HTMLButtonElement | undefined = $state();
  let grip: HTMLElement | undefined = $state();

  /** 마지막으로 선 칸. Tab 으로 들어오는 자리다 */
  let stood = $state.raw<{ row: string; col: string } | null>(null);
  let hovered = $state<string | null>(null);
  /** 표 안에 초점이 있는지. 터치에서는 이때만 행 손잡이가 보인다 */
  let inside = $state(false);
  /** 손잡이가 놓인 높이 */
  let gripTop = $state(0);
  let open = $state.raw<{ what: 'row'; row: string; held?: Press<string> } | { what: 'col' | 'add' | 'filter' | 'kinds'; col: string } | null>(null);
  let drop = $state.raw<{ row: string; y: number } | null>(null);
  let dropX = $state<number | null>(null);
  let dragged = false;

  const clashes = $derived(editor.clashes.get(id));
  const filtered = $derived(isFiltered(table, look));
  const sums = $derived(table.cols.some((c) => c.t === 'money'));
  const here = $derived.by(() => {
    if (stood && rows.some((r) => r.id === stood?.row) && table.cols.some((c) => c.id === stood?.col)) return stood;
    const [r, c] = [rows[0], table.cols[0]];
    return r && c ? { row: r.id, col: c.id } : null;
  });
  const gripRow = $derived(open?.what === 'row' ? open.row : (drop?.row ?? hovered));
  const shownRow = $derived(gripRow !== null && rows.some((r) => r.id === gripRow) ? gripRow : null);

  const key = (row: string, col: string): string => `${row} ${col}`;

  // 행과 열의 순서가 바뀌면 옛 자리에서 옮겨 온다. 열이 바뀌면 칸을, 행만 바뀌면 행을 옮긴다
  const rowOrder = $derived(rows.map((r) => r.id).join(' '));
  const colOrder = $derived(table.cols.map((c) => c.id).join(' '));
  let seen: { rows: string; cols: string } | null = null;
  let plays: (() => void)[] = [];
  /** 여기서 넣은 행은 글쓰기처럼 바로 보인다 */
  let adding = false;
  $effect.pre(() => {
    const now = { rows: rowOrder, cols: colOrder };
    untrack(() => {
      if (seen && body && head) {
        if (now.cols !== seen.cols) plays = [flip(head, 'data-col'), flip(body, 'data-cell')];
        // 합계 줄도 행과 함께 옮겨 간다
        else if (now.rows !== seen.rows) plays = [flip(body, 'data-row', { enter: !adding }), ...(body.parentElement ? [flip(body.parentElement, 'data-sum')] : [])];
      }
      seen = now;
    });
  });

  $effect(() => {
    void rows;
    void table;
    const tr = shownRow === null ? null : rowEl(shownRow);
    if (tr && wrap) gripTop = settledTop(tr) - wrap.getBoundingClientRect().top;
  });

  // 손잡이의 높이를 잰 뒤에 움직인다. 움직이는 동안의 자리를 재면 손잡이가 옛 줄에 남는다
  $effect(() => {
    void rowOrder;
    void colOrder;
    untrack(() => {
      for (const play of plays) play();
      plays = [];
    });
  });

  function rowEl(row: string): HTMLElement | null {
    return body?.querySelector<HTMLElement>(`[data-row="${row}"]`) ?? null;
  }

  function headEl(col: string): HTMLElement | null {
    return head?.querySelector<HTMLElement>(`[data-col="${col}"]`) ?? null;
  }

  /** 칸에 선다. 사라진 칸이면 첫 칸 */
  export function focusCell(row: string, col: string): void {
    const c = cells[key(row, col)];
    if (c) c.focus();
    else focusFirst();
  }

  export function focusFirst(): void {
    if (here) cells[key(here.row, here.col)]?.focus();
    else headEl(table.cols[0]?.id ?? '')?.focus();
  }

  /** 행을 넣고 첫 내용 칸을 고친다 */
  async function add(after: string | null): Promise<void> {
    adding = true;
    const row = onadd(after);
    void tick().then(() => (adding = false));
    if (row === null) return;
    await tick();
    const col = table.cols.find((c) => c.t === 'content') ?? table.cols[0];
    if (col) cells[key(row, col.id)]?.enter();
  }

  function colAt(i: number): Column | undefined {
    return table.cols[i];
  }

  function step(row: string, col: string, dx: number, dy: number): boolean {
    const i = rows.findIndex((r) => r.id === row) + dy;
    const j = table.cols.findIndex((c) => c.id === col) + dx;
    const [r, c] = [rows[i], colAt(j)];
    if (r && c) cells[key(r.id, c.id)]?.focus();
    else if (dy < 0 && i < 0) headEl(col)?.focus();
    else if (dy > 0 && i >= rows.length) adder?.focus();
    return true;
  }

  /** 고치는 글의 끝에서 화살표로 옆 칸에 간다. 맨 위에서 위는 열 머리, 맨 아래에서 아래는 행 추가 */
  function arrow(row: string, col: string, dx: number, dy: number, x: number | null): boolean {
    const i = rows.findIndex((r) => r.id === row) + dy;
    const j = table.cols.findIndex((c) => c.id === col) + dx;
    const [r, c] = [rows[i], colAt(j)];
    if (r && c) cells[key(r.id, c.id)]?.arrive(dx, dy, x);
    else if (dy < 0 && i < 0) headEl(col)?.focus();
    else if (dy > 0 && i >= rows.length) adder?.focus();
    else return false;
    return true;
  }

  /** 고친 뒤 옆 칸이나 아래 칸으로 */
  function move(row: string, col: string, to: 'down' | 'next' | 'prev'): void {
    const i = rows.findIndex((r) => r.id === row);
    const j = table.cols.findIndex((c) => c.id === col);
    if (to === 'down') {
      const r = rows[i + 1];
      if (r) cells[key(r.id, col)]?.focus();
      return;
    }
    const n = i * table.cols.length + j + (to === 'next' ? 1 : -1);
    const r = rows[Math.floor(n / table.cols.length)];
    const c = colAt(n % table.cols.length);
    if (n >= 0 && r && c) cells[key(r.id, c.id)]?.enter();
  }

  function shiftRow(row: string, by: -1 | 1): void {
    if (look.sort) {
      toast.show('정렬을 풀면 순서를 바꿀 수 있어요.');
      return;
    }
    const i = rows.findIndex((r) => r.id === row);
    const other = rows[i + by];
    if (!other) return;
    // 가려진 행이 있어도 보이는 행을 건너뛴다
    const prev = table.rows[table.rows.findIndex((r) => r.id === other.id) - 1]?.id ?? null;
    editor.placeRow(id, row, by > 0 ? other.id : prev);
    const c = stood?.col ?? table.cols[0]?.id ?? '';
    void tick().then(() => rowEl(row)?.contains(document.activeElement) || (open === null && cells[key(row, c)]?.focus()));
  }

  async function removeRow(row: string): Promise<void> {
    if (!(await mayRemoveRow(table, row))) return;
    const i = rows.findIndex((r) => r.id === row);
    const near = rows[i + 1] ?? rows[i - 1];
    const col = stood?.col ?? table.cols[0]?.id ?? '';
    editor.removeRow(id, row);
    void tick().then(() => (near ? cells[key(near.id, col)]?.focus() : adder?.focus()));
  }

  function shiftCol(col: string, by: -1 | 1): void {
    const i = table.cols.findIndex((c) => c.id === col);
    if (!table.cols[i + by]) return;
    editor.placeCol(id, col, (by > 0 ? table.cols[i + 1]?.id : table.cols[i - 2]?.id) ?? null);
    void tick().then(() => headEl(col)?.focus());
  }

  async function removeCol(col: Column): Promise<void> {
    if (table.cols.length < 2) return;
    const n = table.rows.filter((r) => cellKey(own(r, col.id)) !== '').length;
    const name = labelOf(col);
    const detail = (n > 0 ? `${name} 열의 칸 ${n}개가 함께 지워져요.` : `${name} 열에는 적은 것이 없어요.`) + pagesNote(table, col.id);
    if (!(await confirm.ask({ title: '이 열을 지울까요?', detail, action: '지우기', danger: true }))) {
      headEl(col.id)?.focus();
      return;
    }
    const i = table.cols.findIndex((c) => c.id === col.id);
    const near = table.cols[i + 1] ?? table.cols[i - 1];
    editor.removeCol(id, col.id);
    await tick();
    if (near) headEl(near.id)?.focus();
  }

  function onkey(row: string, col: string, e: KeyboardEvent): void {
    const ctrl = e.ctrlKey || e.metaKey;
    const plain = !ctrl && !e.altKey && !e.shiftKey;
    const dx = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0;
    const dy = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (plain && (dx !== 0 || dy !== 0)) step(row, col, dx, dy);
    else if (e.altKey && !ctrl && !e.shiftKey && dy !== 0) shiftRow(row, dy as -1 | 1);
    else if (e.shiftKey && !ctrl && !e.altKey && e.key === 'Enter') void add(row);
    else if (ctrl && !e.altKey && !e.shiftKey && (e.key === 'Backspace' || e.key === 'Delete')) void removeRow(row);
    else if (plain && e.key === 'Home') cells[key(row, table.cols[0]?.id ?? '')]?.focus();
    else if (plain && e.key === 'End') cells[key(row, table.cols.at(-1)?.id ?? '')]?.focus();
    else if (plain && e.key === 'Escape') onleave(0);
    else if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) openRow(row);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function onheadkey(c: Column, e: KeyboardEvent): void {
    if (e.target !== e.currentTarget || e.isComposing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const plain = !ctrl && !e.altKey && !e.shiftKey;
    const by = e.key === 'ArrowLeft' ? -1 : e.key === 'ArrowRight' ? 1 : 0;
    const i = table.cols.findIndex((x) => x.id === c.id);
    if (onundo(e)) return void e.stopPropagation();
    if (plain && by !== 0) headEl(colAt(i + by)?.id ?? '')?.focus();
    else if (e.altKey && !ctrl && !e.shiftKey && by !== 0) shiftCol(c.id, by as -1 | 1);
    else if (plain && (e.key === 'Enter' || e.key === ' ')) open = { what: 'col', col: c.id };
    else if (plain && e.key === 'ArrowDown') rows[0] ? cells[key(rows[0].id, c.id)]?.focus() : adder?.focus();
    else if (plain && e.key === 'ArrowUp') onleave(-1);
    else if (plain && e.key === 'Escape') onleave(0);
    else if (plain && (e.key === 'Delete' || e.key === 'Backspace')) void removeCol(c);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function onaddkey(e: KeyboardEvent): void {
    if (e.isComposing || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
    const last = rows.at(-1);
    const col = stood?.col ?? table.cols[0]?.id ?? '';
    if (e.key === 'ArrowDown') onleave(1);
    else if (e.key === 'Escape') onleave(0);
    else if (e.key === 'ArrowUp') last ? cells[key(last.id, col)]?.focus() : headEl(col)?.focus();
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  // 행 손잡이

  async function openRow(row: string): Promise<void> {
    hovered = row;
    await tick();
    open = { what: 'row', row };
  }

  /** 고치지 않는 칸을 꾹 누르면 그 행의 메뉴를 누른 자리에 띄운다 */
  function heldAt(t: Element): { what: string; el: HTMLElement } | null {
    const cell = t.closest<HTMLElement>('tbody [data-row] > *');
    const row = cell?.parentElement?.dataset.row;
    if (!cell || !row || cell.classList.contains('editing') || t.closest('.pop, button, input')) return null;
    return { what: row, el: cell };
  }

  function onhold(press: Press<string>): void {
    open = { what: 'row', row: press.what, held: press };
  }

  function ongrip(e: PointerEvent): void {
    const row = shownRow;
    if (e.button !== 0 || !body || !wrap || row === null) return;
    dragged = false;
    const top = body.getBoundingClientRect().top - wrap.getBoundingClientRect().top;
    const sortedBy = look.sort !== null;
    dragBlock(
      e,
      body,
      [row],
      {
        onmove: (d) => {
          dragged = true;
          if (!sortedBy) drop = { row, y: d.y + top };
        },
        onend: (after) => {
          drop = null;
          if (sortedBy && after !== undefined) toast.show('정렬을 풀면 순서를 바꿀 수 있어요.');
          else if (after !== undefined) {
            editor.placeRow(id, row, after);
            void tick().then(() => cells[key(row, stood?.col ?? table.cols[0]?.id ?? '')]?.focus());
          }
        },
      },
      'row',
    );
  }

  function rowItems(row: string): MenuItem[] {
    const i = rows.findIndex((r) => r.id === row);
    return [
      { id: 'above', label: '위에 행 추가', icon: 'plus' },
      { id: 'below', label: '아래에 행 추가', icon: 'plus', key: 'Shift Enter' },
      ...(look.sort || i <= 0 ? [] : [{ id: 'up', label: '위로 옮기기', icon: 'arrow-up', key: 'Alt ↑' } as const]),
      ...(look.sort || i >= rows.length - 1 ? [] : [{ id: 'down', label: '아래로 옮기기', icon: 'arrow-down', key: 'Alt ↓' } as const]),
      { id: 'remove', label: '행 지우기', icon: 'trash', key: 'Ctrl Del', danger: true },
    ];
  }

  function pickRow(row: string, what: string): void {
    if (what === 'up' || what === 'down') {
      shiftRow(row, what === 'up' ? -1 : 1);
      return;
    }
    open = null;
    const i = table.rows.findIndex((r) => r.id === row);
    if (what === 'remove') void removeRow(row);
    else void add(what === 'below' ? row : (table.rows[i - 1]?.id ?? null));
  }

  // 열

  function onhead(c: Column, e: PointerEvent): void {
    // 터치로 밀면 표가 가로로 굴러간다. 열은 메뉴로 옮긴다
    if (e.button !== 0 || e.pointerType === 'touch' || !head || !wrap || (e.target as Element).closest('.pop')) return;
    dragged = false;
    const left = wrap.getBoundingClientRect().left;
    dragCol(e, head, c.id, {
      onmove: (x) => {
        dragged = true;
        dropX = x - left;
      },
      onend: (after) => {
        dropX = null;
        if (after === undefined) return;
        editor.placeCol(id, c.id, after);
        void tick().then(() => headEl(c.id)?.focus());
      },
    });
  }

  function onheadclick(c: Column, e: MouseEvent): void {
    if ((e.target as Element).closest('.pop')) return;
    // 끌고 난 뒤의 누름은 메뉴를 열지 않는다
    if (!dragged) open = open?.what === 'col' && open.col === c.id ? null : { what: 'col', col: c.id };
    dragged = false;
  }

  function pickCol(c: Column, what: string): void {
    if (what === 'left' || what === 'right') {
      open = null;
      shiftCol(c.id, what === 'left' ? -1 : 1);
    } else if (what === 'filter' || what === 'kinds' || what === 'add') open = { what, col: c.id };
    else {
      open = null;
      if (what === 'remove') void removeCol(c);
      else if (what === 'asc' || what === 'desc') {
        // 고른 것을 다시 고르면 정렬을 푼다
        const same = look.sort?.col === c.id && look.sort.dir === what;
        tableLooks.set(id, { sort: same ? null : { col: c.id, dir: what } });
      }
    }
  }

  /** 메뉴에서 연 창을 닫으면 열 머리에 선다 */
  function closeCol(col: string): void {
    open = null;
    void tick().then(() => document.activeElement === document.body && headEl(col)?.focus());
  }

  function addCol(after: string, type: ColumnType): void {
    open = null;
    const col = editor.addCol(id, after, type);
    if (col !== null) void tick().then(() => headEl(col)?.focus());
  }

  function clashedCell(row: string, col: string): boolean {
    return clashes !== undefined && (clashes.has(`cell ${row} ${col}`) || clashes.has(`row ${row}`) || clashes.has(`col ${col}`));
  }

  // 고친 뒤 정렬로 자리를 옮기면 초점이 빠진다
  async function settle(row: string, col: string, on: boolean, stay: boolean): Promise<void> {
    onediting(on);
    if (on) return;
    await tick();
    if (stay && document.activeElement === document.body) cells[key(row, col)]?.focus();
  }

  const value = (r: Row, c: Column): CellValue | undefined => own(r, c.id);
</script>

<div
  class="grid"
  role="presentation"
  bind:this={wrap}
  onpointerover={(e) => {
    const tr = (e.target as Element).closest<HTMLElement>('tbody [data-row]');
    if (tr) hovered = tr.dataset.row ?? null;
  }}
  onpointerleave={(e) => e.pointerType !== 'touch' && (hovered = null)}
  onfocusin={(e) => {
    inside = true;
    const tr = (e.target as Element).closest<HTMLElement>('tbody [data-row]');
    if (tr) hovered = tr.dataset.row ?? null;
  }}
  onfocusout={(e) => {
    if (!wrap?.contains(e.relatedTarget as Node | null)) inside = false;
  }}
>
  <div class="tbwrap">
    <table class="tb" role="grid" aria-rowcount={rows.length} use:hold={{ find: heldAt, onhold }}>
      <thead bind:this={head}>
        <tr>
          {#each table.cols as c (c.id)}
            <th
              class:r={c.t === 'money'}
              class:alone={here === null}
              data-col={c.id}
              tabindex={here === null && c === table.cols[0] ? 0 : -1}
              aria-haspopup="menu"
              aria-sort={look.sort?.col === c.id ? (look.sort.dir === 'asc' ? 'ascending' : 'descending') : undefined}
              onkeydown={(e) => onheadkey(c, e)}
              onpointerdown={(e) => onhead(c, e)}
              onclick={(e) => onheadclick(c, e)}
            >
              <span class="name"
                >{labelOf(c)}{#if look.sort?.col === c.id}<Icon name={look.sort.dir === 'asc' ? 'sort-ascending' : 'sort-descending'} size={15} />{/if}{#if filterCount(c, look) > 0}<Icon name="funnel" size={15} />{/if}</span
              >
            </th>
          {/each}
        </tr>
      </thead>
      <tbody bind:this={body}>
        {#each rows as r (r.id)}
          <tr data-row={r.id} class:lit={lit.rows.has(r.id)} class:on={open?.what === 'row' && open.row === r.id} class:moving={drop?.row === r.id}>
            {#each table.cols as c (c.id)}
              <Cell
                bind:this={cells[key(r.id, c.id)]}
                {editor}
                {block}
                table={id}
                row={r.id}
                col={c}
                value={value(r, c)}
                tag="td"
                tabindex={here?.row === r.id && here.col === c.id ? 0 : -1}
                clashed={clashedCell(r.id, c.id)}
                onkey={(e) => onkey(r.id, c.id, e)}
                onmove={(to) => move(r.id, c.id, to)}
                onarrow={(dx, dy, x) => arrow(r.id, c.id, dx, dy, x)}
                onediting={(on, stay) => void settle(r.id, c.id, on, stay)}
                onfocus={() => (stood = { row: r.id, col: c.id })}
                {onundo}
              />
            {/each}
          </tr>
        {:else}
          <tr><td class="sub" colspan={table.cols.length}>{table.rows.length > 0 ? '필터에 맞는 행이 없어요.' : '아직 행이 없어요.'}</td></tr>
        {/each}
      </tbody>
      {#if sums && table.rows.length > 0}
        <tfoot>
          <tr data-sum="" in:fade>
            {#each table.cols as c, i (c.id)}
              {#if c.t === 'money'}{@const sum = sumOf(rows, c)}{#key sum}<td class="r" class:danger={sum < 0} in:fade>{money(sum)}</td>{/key}{:else}<td class="sub">{i === 0 ? (filtered ? '보이는 행 합계' : '합계') : ''}</td>{/if}
            {/each}
          </tr>
        </tfoot>
      {/if}
    </table>
  </div>
  <div class="add"><Button small variant="ghost" icon="plus" bind:el={adder} onclick={() => void add(table.rows.at(-1)?.id ?? null)} onkeydown={onaddkey}>행 추가</Button></div>
  {#if shownRow !== null}
    {@const row = shownRow}
    <button
      type="button"
      class="rowgrip"
      class:idle={!inside && open === null && drop === null}
      tabindex="-1"
      aria-label="행 메뉴"
      aria-haspopup="menu"
      style:top="{gripTop}px"
      bind:this={grip}
      onpointerdown={ongrip}
      oncontextmenu={(e) => e.preventDefault()}
      onclick={() => {
        if (!dragged) open = open?.what === 'row' ? null : { what: 'row', row };
        dragged = false;
      }}
    ></button>
  {/if}
  {#if drop}<div class="dropline" style:top="{drop.y}px"></div>{/if}
  {#if dropX !== null}<div class="dropcol" style:left="{dropX}px"></div>{/if}
</div>

{#if open?.what === 'row' && open.held?.el.isConnected}
  {@const row = open.row}
  {@const held = open.held}
  {#key held}
    <Popover label="행 메뉴" anchor={held.el} point={held.point} loose mark={held.el} width={260} onclose={() => (open = null)}>
      <Menu label="행 메뉴" focus items={rowItems(row)} onpick={(what) => pickRow(row, what)} onclose={() => (open = null)} />
    </Popover>
  {/key}
{:else if open?.what === 'row' && grip}
  {@const row = open.row}
  <Popover label="행 메뉴" anchor={grip} width={260} onclose={() => (open = null)}>
    <Menu label="행 메뉴" focus items={rowItems(row)} onpick={(what) => pickRow(row, what)} onclose={() => (open = null)} />
  </Popover>
{:else if open && open.what !== 'row'}
  {@const what = open.what}
  {@const i = table.cols.findIndex((c) => open !== null && 'col' in open && c.id === open.col)}
  {@const c = table.cols[i]}
  {@const el = c && headEl(c.id)}
  {#if c && el}
    {#key `${what} ${c.id}`}
      {#if what === 'col'}
        <Popover label="열 메뉴" anchor={el} width={280} onclose={() => closeCol(c.id)}>
          <ColumnMenu
            focus
            type={c.t}
            name={labelOf(c)}
            auto={c.name}
            sort={look.sort?.col === c.id ? look.sort.dir : null}
            left={i > 0}
            right={i < table.cols.length - 1}
            removable={table.cols.length > 1}
            onrename={(n) => editor.renameCol(id, c.id, n)}
            onpick={(w) => pickCol(c, w)}
            onclose={() => closeCol(c.id)}
          />
        </Popover>
      {:else if what === 'filter'}
        <Popover label="{labelOf(c)} 필터" anchor={el} width={c.t === 'datetime' ? 320 : 260} onclose={() => closeCol(c.id)}><FilterMenu table={id} col={c} {look} onclose={() => closeCol(c.id)} /></Popover>
      {:else if what === 'kinds'}
        <Popover label="구분 목록" anchor={el} width={320} onclose={() => closeCol(c.id)}><KindList {editor} table={id} col={c.id} /></Popover>
      {:else}
        <Popover label="열 종류" anchor={el} width={240} onclose={() => closeCol(c.id)}>
          <ColumnTypeMenu focus used={table.cols.map((x) => x.name)} onpick={(t) => addCol(c.id, t)} onclose={() => closeCol(c.id)} />
        </Popover>
      {/if}
    {/key}
  {/if}
{/if}

<style>
  .grid { position: relative; }
  th { cursor: pointer; user-select: none; -webkit-user-select: none; outline: none; }
  th:focus { outline: 2px solid var(--focus); outline-offset: -2px; border-radius: 4px; }
  .name { display: inline-flex; align-items: center; gap: 5px; vertical-align: bottom; }
  .grid :global(td.content) { min-width: 132px; }
  .grid :global(td.money) { min-width: 84px; }
  .grid :global(.line) { min-height: 1.65em; }
  .moving { opacity: 0.4; }
  .add { padding-top: 4px; }
  .add :global(button) { padding: 0 12px 0 8px; gap: 6px; }
  .rowgrip {
    position: absolute;
    left: -30px;
    width: 14px;
    height: 20px;
    margin-top: 11px;
    touch-action: none;
    -webkit-touch-callout: none;
    cursor: grab;
    background: radial-gradient(circle, var(--sub) 1.4px, transparent 1.8px) 0 0 / 7px 7px;
  }
  /* 표까지 이어져 있어야 행에서 손잡이로 옮겨 갈 수 있다 */
  .rowgrip::after { content: ''; position: absolute; inset: -11px -17px -11px -8px; }
  .dropline { position: absolute; left: 0; right: 0; height: 3px; margin-top: -1.5px; border-radius: 2px; background: var(--acc); pointer-events: none; transition: top var(--t-fast) var(--ease); animation: show var(--t-fast) var(--ease); }
  .dropcol { position: absolute; top: 0; bottom: 40px; width: 3px; margin-left: -1.5px; border-radius: 2px; background: var(--acc); pointer-events: none; transition: left var(--t-fast) var(--ease); animation: show var(--t-fast) var(--ease); }
  @keyframes show { from { opacity: 0; } }
  @media (hover: hover) {
    th:hover { color: var(--ink); background: var(--sel); border-radius: 4px 4px 0 0; }
  }
  /* 모바일 터치에서는 칸에 선 행에만 보인다 */
  @media (hover: none) and (max-width: 1023.98px) {
    .rowgrip.idle { opacity: 0; pointer-events: none; }
  }
  /* 좁은 화면은 여백이 좁아 손잡이를 여백 안에 둔다 */
  @media (max-width: 1023.98px) {
    .rowgrip { left: -20px; }
    .rowgrip::after { inset: -12px -8px; }
  }
  /* 고치지 않는 칸은 꾹 누르면 행 메뉴가 뜬다. 기기의 메뉴와 글 고르기는 띄우지 않는다 */
  @media (hover: none) {
    tbody :global(.cell:not(.editing)) { -webkit-touch-callout: none; -webkit-user-select: none; user-select: none; }
  }
</style>
