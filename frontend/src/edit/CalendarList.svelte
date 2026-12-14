<script lang="ts">
  import { untrack } from 'svelte';
  import { entriesOf, firstMonth, groupByDay, nameOfRow, type Entry } from '../lib/calendar';
  import { addMonths, dateLabel, dayNum, monthGrid, monthLabel, monthOf, sameMonth, today, WEEKDAYS } from '../lib/dates';
  import { kindOf, labelOf, money, own, type Row, type Table } from '../lib/page';
  import { follow } from '../lib/follow.svelte';
  import { hold, type Press } from '../lib/hold';
  import { dateColOf, type TableLook } from '../lib/table-view';
  import Sheet from '../mobile/Sheet.svelte';
  import type { Editor } from '../stores/editor.svelte';
  import { lit } from '../stores/lit.svelte';
  import Button from '../ui/Button.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import Tag from '../ui/Tag.svelte';
  import { mayRemoveRow } from './cell-pages';
  import RowCard from './RowCard.svelte';

  interface Props {
    editor: Editor;
    block: string;
    id: string;
    table: Table;
    look: TableLook;
    rows: readonly Row[];
    /** 새 행을 넣고 그 id 를 준다 */
    onadd: (cells: Omit<Row, 'id'>) => string | null;
    onundo: (e: KeyboardEvent) => boolean;
  }
  let { editor, block, id, table, look, rows, onadd, onundo }: Props = $props();

  // 모바일 캘린더는 날마다 점을 찍은 달력과 그 아래 한 줄씩의 목록이다. 줄을 누르면 그 행을 시트에서 고친다
  const DOTS = 3;
  const now = today();

  const date = $derived(dateColOf(table, look));
  const all = $derived(date ? entriesOf(table, rows, date, editor.page) : { dated: [], undated: [] });
  let month = $state.raw(untrack(() => firstMonth(all.dated, now)));
  /** 고른 날. 없으면 그 달을 모두 보인다 */
  let day = $state<string | null>(null);
  let open = $state.raw<{ row: string; fresh: boolean } | null>(null);
  let sheet: Sheet | undefined = $state();

  const days = $derived(monthGrid(month));
  const byDay = $derived(groupByDay(all.dated));
  const shown = $derived([...byDay].filter(([d]) => (day === null ? sameMonth(monthOf(d), month) : d === day)));

  let listEl: HTMLElement | undefined = $state();
  follow(() => listEl, 'data-slot', () => shown);
  const checks = $derived(table.cols.filter((c) => c.t === 'check'));
  const kinds = $derived(table.cols.filter((c) => c.t === 'kind'));
  const amount = $derived(table.cols.find((c) => c.t === 'money'));
  const opened = $derived(open === null ? undefined : table.rows.find((r) => r.id === open?.row));

  // 고치던 행이 다른 곳에서 지워졌다
  $effect(() => {
    if (open !== null && !opened) sheet?.close();
  });

  function go(by: number): void {
    month = addMonths(month, by);
    day = null;
  }

  function pick(d: string): void {
    day = day === d ? null : d;
    if (!sameMonth(monthOf(d), month)) month = monthOf(d);
  }

  function add(): void {
    if (!date || day === null) return;
    const row = onadd({ [date.id]: day } as unknown as Omit<Row, 'id'>);
    if (row !== null) open = { row, fresh: true };
  }

  /** 지울 행. 시트가 다 내려간 뒤에 지워 내용이 먼저 사라지지 않게 한다 */
  let doomed: string | null = null;

  function remove(row: string): void {
    doomed = row;
    sheet?.close();
  }

  function closed(): void {
    open = null;
    const row = doomed;
    doomed = null;
    if (row !== null) void mayRemoveRow(table, row).then((yes) => yes && editor.removeRow(id, row));
  }

  // 줄을 꾹 누르면 그 행의 메뉴가 누른 자리에 뜬다
  let held = $state.raw<Press<string> | null>(null);

  function heldAt(t: Element): { what: string; el: HTMLElement } | null {
    const li = t.closest<HTMLElement>('li[data-row]');
    if (!li?.dataset.row || t.closest('.check')) return null;
    return { what: li.dataset.row, el: li };
  }

  function pickHeld(row: string, what: string): void {
    held = null;
    if (what === 'edit') open = { row, fresh: false };
    else if (what === 'remove') void mayRemoveRow(table, row).then((yes) => yes && editor.removeRow(id, row));
  }

  function timeLabel(e: Entry): string {
    return e.day === '' ? '' : (e.time ?? '하루');
  }
</script>

{#snippet list(entries: readonly Entry[])}
  <ul use:hold={{ find: heldAt, onhold: (p) => (held = p) }}>
    {#each entries as e (e.row.id)}
      {@const v = amount ? own(e.row, amount.id) : undefined}
      <li class:lit={lit.rows.has(e.row.id)} data-row={e.row.id} data-slot={e.row.id}>
        <button type="button" class="open" aria-haspopup="dialog" onclick={() => (open = { row: e.row.id, fresh: false })}>
          <i class="bar g{e.color}" aria-hidden="true"></i>
          {#if e.day !== ''}<span class="time num" class:sub={e.time === null}>{timeLabel(e)}</span>{/if}
          <span class="main">
            <span class="name" class:done={e.done}>{e.name}</span>
            {#if kinds.some((c) => kindOf(c, own(e.row, c.id)))}
              <span class="tags">{#each kinds as c (c.id)}{@const k = kindOf(c, own(e.row, c.id))}{#if k}<Tag kind={k} />{/if}{/each}</span>
            {/if}
          </span>
          {#if typeof v === 'number'}<span class="num amount" class:danger={v < 0}>{money(v)}</span>{/if}
        </button>
        {#each checks as c (c.id)}
          {@const on = own(e.row, c.id) === true}
          <span class="check"><CheckBox checked={on} label="{e.name} {labelOf(c)} {on ? '함' : '안 함'}" onchange={(to) => editor.setCell({ table: id, row: e.row.id, col: c.id }, to)} /></span>
        {/each}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="head">
  <b class="num grow" aria-live="polite">{monthLabel(month)}{#if date && table.cols.filter((c) => c.t === 'datetime').length > 1}<span class="sub">{labelOf(date)}</span>{/if}</b>
  <Button
    small
    variant="ghost"
    onclick={() => {
      month = monthOf(now);
      day = null;
    }}>오늘</Button
  >
  <Button small variant="ghost" icon="caret-left" aria-label="이전 달" onclick={() => go(-1)} />
  <Button small variant="ghost" icon="caret-right" aria-label="다음 달" onclick={() => go(1)} />
</div>
<div class="grid num" role="group" aria-label={monthLabel(month)}>
  {#each WEEKDAYS as w (w)}<span class="w">{w}</span>{/each}
  {#each days as d (d)}
    {@const items = byDay.get(d) ?? []}
    <button
      type="button"
      class:out={!sameMonth(monthOf(d), month)}
      class:on={d === day}
      class:now={d === now}
      aria-label="{dateLabel(d)}{items.length > 0 ? `, ${items.length}개` : ''}"
      aria-pressed={d === day}
      onclick={() => pick(d)}
    >
      <span class="no">{dayNum(d)}</span>
      <span class="dots">{#each items.slice(0, DOTS) as e (e.row.id)}<i class="g{e.color}" class:done={e.done}></i>{/each}{#if items.length > DOTS}<span class="more">+</span>{/if}</span>
    </button>
  {/each}
</div>
<!-- 날을 고르거나 달을 넘기거나 행이 바뀌면 줄이 옛 자리에서 오고 간다 -->
<div class="days" bind:this={listEl}>
  {#each shown as [d, items] (d)}
    <h3 class="num" data-slot="day {d}">{dateLabel(d)}</h3>
    {@render list(items)}
  {:else}
    <p class="sub none">{day === null ? '이 달에는 없어요.' : '이날에는 없어요.'}</p>
  {/each}
</div>
{#if day !== null && date}
  <div class="add"><Button small variant="ghost" icon="plus" onclick={add}>행 추가</Button></div>
{/if}
{#if all.undated.length > 0 && day === null}
  <h3>{date ? labelOf(date) : '일시'} 없음</h3>
  {@render list(all.undated)}
{/if}

{#if held?.el.isConnected}
  {@const row = held.what}
  {#key held}
    <Popover label="행 메뉴" anchor={held.el} point={held.point} loose mark={held.el} width={220} onclose={() => (held = null)}>
      <Menu
        label="행 메뉴"
        focus
        items={[
          { id: 'edit', label: '고치기', icon: 'pencil-simple' },
          { id: 'remove', label: '행 지우기', icon: 'trash', danger: true },
        ]}
        onpick={(what) => pickHeld(row, what)}
        onclose={() => (held = null)}
      />
    </Popover>
  {/key}
{/if}

<!-- 행이 사라져도 시트는 스스로 내려가며 닫힌다 -->
{#if open}
  <Sheet bind:this={sheet} title={(opened && nameOfRow(table, opened, editor.page)) || '이름 없음'} onclosed={closed}>
    {#if opened}
      {@const row = opened}
      <RowCard {editor} {block} {id} {table} {row} fresh={open.fresh} onremove={() => remove(row.id)} {onundo} />
    {/if}
  </Sheet>
{/if}

<style>
  .head { display: flex; align-items: center; }
  b { font-weight: 600; }
  b .sub { margin-left: 10px; font-weight: 400; font-size: var(--fs-small); }
  .grid { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); margin-top: 4px; font-size: var(--fs-small); border-bottom: 1px solid var(--line); padding-bottom: 8px; }
  .w { display: grid; place-items: center; height: 28px; color: var(--sub); font-size: var(--fs-tiny); }
  .grid button { display: flex; flex-direction: column; align-items: center; gap: 2px; min-height: 48px; padding-top: 5px; border-radius: var(--r); }
  .no { display: grid; place-items: center; min-width: 24px; height: 24px; }
  .now .no { border-radius: 50%; background: var(--acc); color: var(--on); font-weight: 600; }
  .out { color: var(--sub); }
  .grid button { transition: background-color var(--t-fast) var(--ease); }
  .grid .on { background: var(--sel); }
  .dots { display: flex; align-items: center; gap: 3px; height: 8px; }
  .dots i { width: 7px; height: 7px; border-radius: 50%; box-shadow: inset 0 0 0 1px rgba(20, 21, 22, 0.16); }
  .dots i { transition: opacity var(--t) var(--ease); }
  .dots .done { opacity: 0.5; }
  .more { color: var(--sub); font-size: var(--fs-tiny); line-height: 8px; }
  h3 { margin: 18px 0 4px; color: var(--sub); font-size: var(--fs-small); }
  .none { margin-top: 18px; }
  ul { display: flex; flex-direction: column; }
  li { display: flex; align-items: center; gap: 4px; border-bottom: 1px solid var(--line); border-radius: var(--rc); }
  li:last-child { border-bottom: 0; }
  .open { display: flex; align-items: center; gap: 12px; flex: 1; min-width: 0; min-height: 52px; padding: 8px 6px 8px 0; text-align: left; border-radius: var(--rc); transition: background-color var(--t-fast) var(--ease); }
  .open:active { background: var(--sel); }
  .open { -webkit-touch-callout: none; -webkit-user-select: none; user-select: none; }
  .bar { align-self: stretch; width: 4px; flex-shrink: 0; border-radius: 2px; box-shadow: inset 0 0 0 1px rgba(20, 21, 22, 0.08); }
  .time { flex-shrink: 0; min-width: 3em; font-size: var(--fs-small); }
  .main { display: flex; flex-direction: column; gap: 3px; flex: 1; min-width: 0; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; transition: color var(--t) var(--ease); }
  .done { color: var(--sub); text-decoration: line-through; }
  .tags { display: flex; flex-wrap: wrap; gap: 4px; }
  .amount { flex-shrink: 0; font-size: var(--fs-menu); }
  .check { display: grid; place-items: center; width: var(--tap); height: var(--tap); flex-shrink: 0; }
  .add { display: flex; justify-content: center; padding-top: 8px; }
  .add :global(button) { padding: 0 12px 0 8px; gap: 6px; }
</style>
