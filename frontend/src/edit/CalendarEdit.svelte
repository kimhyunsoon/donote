<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { entriesOf, firstMonth, groupByDay, moved, type Entry } from '../lib/calendar';
  import { addDays, addMonths, dateLabel, dayNum, firstDay, monthGrid, monthLabel, monthOf, sameMonth, today, WEEKDAYS } from '../lib/dates';
  import type { MenuItem } from '../lib/menu';
  import { duration, easing, flip } from '../lib/motion';
  import { labelOf, own, type Row, type Table } from '../lib/page';
  import { dateColOf, type TableLook } from '../lib/table-view';
  import type { Editor } from '../stores/editor.svelte';
  import { tableLooks } from '../stores/table-looks.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import { rollBy } from './drag';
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
    onleave: (by: -1 | 0 | 1) => void;
    onundo: (e: KeyboardEvent) => boolean;
  }
  let { editor, block, id, table, look, rows, onadd, onleave, onundo }: Props = $props();

  const START = 5;
  const now = today();

  const date = $derived(dateColOf(table, look));
  const dates = $derived(table.cols.filter((c) => c.t === 'datetime'));
  const all = $derived(date ? entriesOf(table, rows, date, editor.page) : { dated: [], undated: [] });
  const byDay = $derived(groupByDay(all.dated));

  let month = $state.raw(untrack(() => firstMonth(all.dated, now)));
  let stood = $state(untrack(() => firstStood(month)));
  const days = $derived(monthGrid(month));
  /** Tab 으로 들어오는 날 */
  const tab = $derived(days.includes(stood) ? stood : firstStood(month));

  let root: HTMLElement | undefined = $state();
  let open = $state.raw<{ row: string; fresh: boolean; anchor: HTMLElement } | null>(null);
  let dateMenu = $state.raw<HTMLElement | null>(null);
  let drag = $state.raw<{ row: string; day: string | null } | null>(null);
  let dragged = false;

  const opened = $derived(open === null ? undefined : table.rows.find((r) => r.id === open?.row));

  // 일정이 다른 날로 옮겨 가면 옛 자리에서 오고, 달이 바뀌면 그 쪽에서 밀려 들어온다
  const monthKey = $derived(month.y * 12 + month.m);
  const placed = $derived([...all.dated.map((x) => `${x.row.id}@${x.day}`), ...all.undated.map((x) => x.row.id)].join(' '));
  let seen: { month: number; placed: string } | null = null;
  let play: (() => void) | null = null;
  $effect.pre(() => {
    const now = { month: monthKey, placed };
    untrack(() => {
      if (seen && root) {
        const grid = root.querySelector<HTMLElement>('.cal');
        const by = Math.sign(now.month - seen.month) * 16;
        if (by !== 0) play = () => grid?.animate([{ opacity: 0, transform: `translateX(${by}px)` }, { opacity: 1, transform: 'none' }], { duration: duration('--t'), easing: easing('--ease') });
        else if (now.placed !== seen.placed) play = flip(root, 'data-entry', { enter: true });
      }
      seen = now;
    });
  });
  $effect(() => {
    void monthKey;
    void placed;
    untrack(() => {
      play?.();
      play = null;
    });
  });

  // 고치던 행이 다른 곳에서 지워졌다
  $effect(() => {
    if (open !== null && !opened) open = null;
  });

  function firstStood(m: { y: number; m: number }): string {
    return sameMonth(monthOf(now), m) ? now : firstDay(m);
  }

  function dayEl(day: string): HTMLElement | null {
    return root?.querySelector<HTMLElement>(`[data-day="${day}"]`) ?? null;
  }

  function entryEl(row: string): HTMLElement | null {
    return root?.querySelector<HTMLElement>(`[data-entry="${row}"]`) ?? null;
  }

  async function goDay(day: string): Promise<void> {
    stood = day;
    if (!days.includes(day)) month = monthOf(day);
    await tick();
    dayEl(day)?.focus();
  }

  export function focusFirst(): void {
    void goDay(tab);
  }

  /** 되돌린 뒤 그 행의 날로 */
  export function focusRow(row: string): void {
    const e = all.dated.find((x) => x.row.id === row);
    if (open?.row === row) return;
    if (!e) {
      const el = entryEl(row);
      if (el) el.focus();
      else focusFirst();
      return;
    }
    if (!days.includes(e.day)) month = monthOf(e.day);
    void tick().then(() => entryEl(row)?.focus());
  }

  function go(by: number): void {
    month = addMonths(month, by);
  }

  async function show(row: string, fresh = false): Promise<void> {
    await tick();
    const anchor = entryEl(row);
    if (anchor) open = { row, fresh, anchor };
  }

  function add(day: string): void {
    if (!date) return;
    const row = onadd({ [date.id]: day } as unknown as Omit<Row, 'id'>);
    stood = day;
    if (row !== null) void show(row, true);
  }

  function place(row: string, day: string): void {
    const r = table.rows.find((x) => x.id === row);
    if (!r || !date) return;
    const at = own(r, date.id);
    editor.setCell({ table: id, row, col: date.id }, moved(typeof at === 'string' ? at : undefined, day));
  }

  async function remove(row: string): Promise<void> {
    if (!(await mayRemoveRow(table, row))) return;
    const e = all.dated.find((x) => x.row.id === row);
    open = null;
    editor.removeRow(id, row);
    void goDay(e?.day ?? tab);
  }

  function close(): void {
    const row = open?.row;
    open = null;
    // 새 행이거나 날짜를 옮겼으면 그 일정에 선다
    void tick().then(() => {
      const at = document.activeElement;
      if (row !== undefined && (at === document.body || (at instanceof HTMLElement && at.dataset.day !== undefined))) entryEl(row)?.focus();
    });
  }

  // 키보드

  function arrow(e: KeyboardEvent): number {
    return { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }[e.key] ?? 0;
  }

  function ondaykey(day: string, e: KeyboardEvent): void {
    if (e.target !== e.currentTarget || e.isComposing || e.altKey || e.ctrlKey || e.metaKey) return;
    const by = arrow(e);
    const list = byDay.get(day) ?? [];
    if (by !== 0 && !e.shiftKey) void goDay(addDays(day, by));
    else if (e.key === 'PageUp' || e.key === 'PageDown') void goDay(addDays(day, e.key === 'PageUp' ? -28 : 28));
    else if (e.key === 'Enter' && e.shiftKey) add(day);
    else if (e.key === 'Enter' && list[0]) entryEl(list[0].row.id)?.focus();
    else if (e.key === 'Enter') add(day);
    else if (e.key === 'Escape') onleave(0);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function onentrykey(x: Entry, list: readonly Entry[], e: KeyboardEvent): void {
    if (e.target !== e.currentTarget || e.isComposing) return;
    const ctrl = e.ctrlKey || e.metaKey;
    const i = list.findIndex((y) => y.row.id === x.row.id);
    const by = arrow(e);
    if (onundo(e)) return void e.stopPropagation();
    if (e.altKey && !ctrl && by !== 0 && x.day !== '') {
      const to = addDays(x.day, by);
      place(x.row.id, to);
      stood = to;
      if (!days.includes(to)) month = monthOf(to);
      void tick().then(() => entryEl(x.row.id)?.focus());
    } else if (e.altKey) return;
    else if ((e.key === 'ArrowUp' || e.key === 'ArrowDown') && !ctrl) {
      const next = list[i + (e.key === 'ArrowUp' ? -1 : 1)];
      if (next) entryEl(next.row.id)?.focus();
      else if (x.day !== '') void goDay(x.day);
    } else if ((ctrl && (e.key === 'Delete' || e.key === 'Backspace')) || (!ctrl && e.key === 'Delete')) void remove(x.row.id);
    else if (e.key === 'Escape') x.day === '' ? onleave(0) : void goDay(x.day);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  // 끌어 옮기기

  function onentry(x: Entry, e: PointerEvent): void {
    if (e.button !== 0) return;
    const chip = e.currentTarget as HTMLElement;
    const scroller = chip.closest<HTMLElement>('[data-scroll]');
    const from = { x: e.clientX, y: e.clientY };
    let at = from;
    let frame = 0;
    dragged = false;
    const find = (): void => {
      const el = document.elementFromPoint(at.x, at.y)?.closest<HTMLElement>('[data-day]');
      drag = { row: x.row.id, day: el && root?.contains(el) ? (el.dataset.day ?? null) : null };
    };
    // 위아래 가장자리에서는 화면을 굴린다
    const roll = (): void => {
      frame = requestAnimationFrame(roll);
      const by = rollBy(at.y, scroller);
      if (by === 0 || !scroller) return;
      scroller.scrollBy(0, by);
      find();
    };
    const move = (m: PointerEvent): void => {
      at = { x: m.clientX, y: m.clientY };
      if (!dragged) {
        if (Math.hypot(at.x - from.x, at.y - from.y) < START) return;
        dragged = true;
        frame = requestAnimationFrame(roll);
      }
      find();
    };
    const stop = (): void => {
      cancelAnimationFrame(frame);
      chip.removeEventListener('pointermove', move);
      chip.removeEventListener('pointerup', up);
      chip.removeEventListener('pointercancel', stop);
      window.removeEventListener('keydown', key, true);
      drag = null;
    };
    const up = (): void => {
      const day = drag?.day ?? null;
      const on = dragged;
      stop();
      if (!on || day === null || day === x.day) return;
      place(x.row.id, day);
      stood = day;
      void tick().then(() => entryEl(x.row.id)?.focus({ preventScroll: true }));
    };
    const key = (k: KeyboardEvent): void => {
      if (k.key !== 'Escape' || !dragged) return;
      k.preventDefault();
      k.stopPropagation();
      stop();
    };
    chip.setPointerCapture(e.pointerId);
    chip.addEventListener('pointermove', move);
    chip.addEventListener('pointerup', up);
    chip.addEventListener('pointercancel', stop);
    window.addEventListener('keydown', key, true);
  }

  function onentryclick(x: Entry): void {
    // 끌고 난 뒤의 누름은 열지 않는다
    if (!dragged) {
      if (open?.row === x.row.id) close();
      else void show(x.row.id);
    }
    dragged = false;
  }

  const dateItems = $derived<MenuItem[]>(dates.map((c) => ({ id: c.id, label: labelOf(c), checked: c.id === date?.id })));
</script>

{#snippet chip(x: Entry, list: readonly Entry[])}
  <button
    type="button"
    class="ev g{x.color}"
    class:done={x.done}
    class:moving={drag?.row === x.row.id}
    class:open={open?.row === x.row.id}
    tabindex="-1"
    data-entry={x.row.id}
    aria-haspopup="dialog"
    aria-label="{x.name}{x.day === '' ? '' : `, ${dateLabel(x.time ? `${x.day}T${x.time}` : x.day)}`}"
    onpointerdown={(e) => onentry(x, e)}
    onkeydown={(e) => onentrykey(x, list, e)}
    onclick={() => onentryclick(x)}>{x.name}</button
  >
{/snippet}

<div class="calendar" role="presentation" bind:this={root}>
  <div class="head">
    <b class="num" aria-live="polite">{monthLabel(month)}</b>
    {#if dates.length > 1 && date}
      <Button small variant="ghost" aria-haspopup="menu" aria-expanded={dateMenu !== null} onclick={(e) => (dateMenu = dateMenu ? null : e.currentTarget)}>{labelOf(date)}<Icon name="caret-down" size={14} /></Button>
    {/if}
    <span class="grow"></span>
    <Button
      small
      variant="ghost"
      onclick={() => {
        month = monthOf(now);
        stood = now;
      }}>오늘</Button
    >
    <Button small variant="ghost" icon="caret-left" aria-label="이전 달" onclick={() => go(-1)} />
    <Button small variant="ghost" icon="caret-right" aria-label="다음 달" onclick={() => go(1)} />
  </div>
  <div class="cal" role="grid" aria-label={monthLabel(month)}>
    {#each WEEKDAYS as w (w)}<div class="h">{w}</div>{/each}
    {#each days as d (d)}
      {@const list = byDay.get(d) ?? []}
      <div
        class="day"
        class:o={!sameMonth(monthOf(d), month)}
        class:target={drag?.day === d}
        data-day={d}
        role="gridcell"
        tabindex={d === tab ? 0 : -1}
        aria-label="{dateLabel(d)}{list.length > 0 ? `, ${list.length}개` : ''}"
        onkeydown={(e) => ondaykey(d, e)}
        onfocus={() => (stood = d)}
      >
        <span class="no" class:now={d === now}>{dayNum(d)}</span>
        <button type="button" class="plus" tabindex="-1" aria-label="{dateLabel(d)}에 행 추가" onclick={() => add(d)}><Icon name="plus" size={14} /></button>
        {#each list as x (x.row.id)}{@render chip(x, list)}{/each}
      </div>
    {/each}
  </div>
  {#if all.undated.length > 0}
    <div class="undated">
      <span class="sub">{date ? labelOf(date) : '일시'} 없음</span>
      <div class="chips">{#each all.undated as x (x.row.id)}{@render chip(x, all.undated)}{/each}</div>
    </div>
  {/if}
</div>

{#if open && opened}
  {#key open.row}
    <Popover label="행" anchor={open.anchor} width={440} onclose={close}>
      <RowCard {editor} {block} {id} {table} row={opened} fresh={open.fresh} onremove={() => open && void remove(open.row)} {onundo} />
    </Popover>
  {/key}
{:else if dateMenu}
  <Popover label="날짜로 볼 열" anchor={dateMenu} width={220} onclose={() => (dateMenu = null)}>
    <Menu
      label="날짜로 볼 열"
      focus
      items={dateItems}
      onpick={(c) => {
        tableLooks.set(id, { date: c === dates[0]?.id ? null : c });
        dateMenu = null;
      }}
      onclose={() => (dateMenu = null)}
    />
  </Popover>
{/if}

<style>
  .head { display: flex; align-items: center; gap: 2px; margin-bottom: 6px; }
  .head b { padding: 0 8px 0 6px; font-weight: 600; font-size: var(--fs-body); }
  .head :global(button) { gap: 6px; }
  .day { position: relative; padding-bottom: 8px; outline: none; transition: background-color var(--t-fast) var(--ease); }
  .day:focus { outline: 2px solid var(--focus); outline-offset: -2px; }
  .target { background: var(--sel); }
  .no { display: inline-grid; align-items: center; height: 22px; }
  .o > .ev { opacity: 0.6; }
  .ev { width: 100%; text-align: left; touch-action: none; transition: opacity var(--t) var(--ease), box-shadow var(--t-fast) var(--ease); }
  .ev:focus-visible { outline-offset: 1px; }
  .ev.open { box-shadow: 0 0 0 2px var(--ink); }
  .done { text-decoration: line-through; opacity: 0.6; }
  .moving { opacity: 0.4; }
  .plus { position: absolute; right: 4px; top: 5px; display: grid; place-items: center; width: 22px; height: 22px; border-radius: var(--rc); color: var(--sub); opacity: 0; transition: opacity var(--t-fast) var(--ease), background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .plus:focus-visible { opacity: 1; }
  @media (hover: hover) {
    .day:hover > .plus { opacity: 1; }
    .plus:hover { background: var(--sel); color: var(--ink); }
  }
  .undated { display: flex; gap: 12px; align-items: baseline; padding: 12px 6px 0; font-size: var(--fs-small); }
  .undated > .sub { flex-shrink: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px 6px; min-width: 0; }
  .chips .ev { width: auto; max-width: 220px; margin: 0; font-size: var(--fs-tiny); }
</style>
