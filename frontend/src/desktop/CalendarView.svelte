<script lang="ts">
  import { dayLabel, dayNum, monthGrid, monthLabel, monthOf, sameMonth, timeOf, today, WEEKDAYS } from '../lib/dates';
  import type { Column, TableDoc } from '../lib/doc';
  import { byDay, isOver, type CalEntry } from '../lib/events';
  import { pickFiles } from '../lib/upload';
  import EventDetail from '../parts/EventDetail.svelte';
  import EventLine from '../parts/EventLine.svelte';
  import Icon from '../parts/Icon.svelte';
  import { uploadToCell } from '../stores/attach';
  import type { CalState } from '../stores/calendar.svelte';

  interface Props {
    cal: CalState;
    entries: CalEntry[];
    title?: string;
    table?: TableDoc;
    linked?: boolean;
    error?: string;
    onretry?: () => void;
  }
  let { cal, entries, title = '', table, linked = false, error = '', onretry }: Props = $props();

  const MAX = 3;

  const days = $derived(monthGrid(cal.month));
  const map = $derived(byDay(entries, days[0] ?? '', days.at(-1) ?? ''));
  const open = $derived(entries.find((e) => e.key === cal.open) ?? null);
  const list = $derived(map.get(cal.day) ?? []);
  const now = today();

  async function attach(t: TableDoc, rowId: string, column: Column): Promise<void> {
    await uploadToCell(t, rowId, column.key, await pickFiles());
  }
</script>

<div class="view">
  <div class="head">
    {#if title}<h1>{title}</h1>{/if}
    <h2>{monthLabel(cal.month)}</h2>
    <button class="tool" aria-label="이전 달" onclick={() => cal.move(-1)}><Icon name="back" size={18} /></button>
    <button class="tool" aria-label="다음 달" onclick={() => cal.move(1)}><Icon name="chevron" size={18} /></button>
    <button class="today" onclick={() => cal.goToday()}>오늘</button>
    {#if error}<span class="error">{error}</span><button class="today" onclick={onretry}>다시 시도</button>{/if}
  </div>
  <div class="split">
    <div class="month">
      {#each WEEKDAYS as w (w)}<div class="weekday">{w}</div>{/each}
      <div class="days" style:--weeks={days.length / 7}>
        {#each days as d (d)}
          {@const items = map.get(d) ?? []}
          {@const shown = items.length > MAX ? items.slice(0, MAX - 1) : items}
          <div class="day" class:out={!sameMonth(monthOf(d), cal.month)} class:picked={d === cal.day}>
            <button class="num" class:now={d === now} aria-label={dayLabel(d)} aria-pressed={d === cal.day} onclick={() => cal.pick(d)}>{dayNum(d)}</button>
            {#each shown as e (e.key)}
              <button class="event" class:over={isOver(e)} class:on={e.key === cal.open} title={e.title} onclick={() => cal.show(e, d)}>
                {#if timeOf(e.start) && d === e.start.slice(0, 10)}<span class="time">{timeOf(e.start)}</span>{/if}{e.title}
              </button>
            {/each}
            {#if items.length > shown.length}
              <button class="more" onclick={() => cal.pick(d)}>외 {items.length - shown.length}개</button>
            {/if}
          </div>
        {/each}
      </div>
    </div>
    <aside aria-label="자세한 내용">
      {#if open}
        <div class="top">
          <h3 class:done={isOver(open)}>{open.title}</h3>
          <button class="tool" aria-label="자세한 내용 닫기" onclick={() => (cal.open = null)}><Icon name="close" size={16} /></button>
        </div>
        <EventDetail entry={open} {table} {linked} onattach={(t, row, c) => void attach(t, row, c)} />
      {:else}
        <div class="top"><h3>{dayLabel(cal.day)}</h3></div>
        {#each list as e (e.key)}
          <EventLine entry={e} onpick={() => cal.show(e)} />
        {:else}
          <p class="sub">일정이 없어요</p>
        {/each}
      {/if}
    </aside>
  </div>
</div>

<style>
  .view { height: 100%; display: flex; flex-direction: column; }
  .head { display: flex; align-items: center; gap: 4px; padding-bottom: 10px; flex-shrink: 0; min-width: 0; }
  h1 { font-size: 1.6rem; font-weight: 700; margin-right: 12px; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  h2 { font-size: 1.07rem; font-weight: 600; white-space: nowrap; }
  .tool { width: 34px; height: 34px; display: grid; place-items: center; flex-shrink: 0; border-radius: 8px; color: var(--text-sub); }
  .tool:hover, .today:hover { background: var(--hover); }
  .today { min-height: 34px; padding: 0 12px; border: 1px solid var(--border); border-radius: 8px; font-size: 0.9rem; white-space: nowrap; }
  .error { margin-left: 8px; color: var(--danger); font-size: 0.9rem; }
  .split { flex: 1; min-height: 0; display: flex; gap: 16px; }
  .month { flex: 1; min-width: 0; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); grid-template-rows: auto minmax(0, 1fr); }
  .weekday { padding: 4px 8px; font-size: 0.83rem; color: var(--text-sub); }
  .days {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: subgrid;
    grid-template-rows: repeat(var(--weeks), minmax(104px, 1fr));
    border-top: 1px solid var(--border);
    border-left: 1px solid var(--border);
    overflow-y: auto;
  }
  .month { container-type: inline-size; }
  .day { display: flex; flex-direction: column; gap: 2px; min-width: 0; padding: 3px; border-right: 1px solid var(--border); border-bottom: 1px solid var(--border); }
  .day.picked { background: var(--side); }
  .num { align-self: flex-start; min-width: 26px; height: 26px; border-radius: 13px; font-size: 0.87rem; font-variant-numeric: tabular-nums; }
  .num:hover { background: var(--hover); }
  .num.now { background: var(--solid); color: var(--on-solid); font-weight: 700; }
  .out .num:not(.now) { color: var(--text-sub); opacity: 0.6; }
  .event {
    width: 100%;
    min-height: 22px;
    padding: 0 6px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--event) 16%, transparent);
    font-size: 0.83rem;
    line-height: 22px;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .event.on { box-shadow: inset 0 0 0 1.5px var(--event); }
  .event.over { background: var(--hover); color: var(--text-sub); text-decoration: line-through; }
  .time { margin-right: 4px; font-variant-numeric: tabular-nums; opacity: 0.75; }
  /* 칸이 좁으면 제목이 보이게 시각을 뺀다. 시각은 옆의 자세한 내용에 있다 */
  @container (max-width: 840px) {
    .time { display: none; }
  }
  .more { padding: 0 6px; font-size: 0.8rem; color: var(--text-sub); text-align: left; min-height: 20px; }
  .more:hover { text-decoration: underline; }
  aside { width: 260px; flex-shrink: 0; overflow-y: auto; padding-left: 16px; border-left: 1px solid var(--border); }
  .top { display: flex; align-items: flex-start; justify-content: space-between; gap: 8px; margin-bottom: 8px; }
  h3 { margin: 0; font-size: 1.07rem; line-height: 34px; overflow-wrap: anywhere; }
  h3.done { color: var(--text-sub); text-decoration: line-through; }
  @media (pointer: coarse) {
    .tool { width: 44px; height: 44px; }
    .today, .event, .more { min-height: 44px; }
    .num { min-width: 44px; height: 44px; }
    .days { grid-template-rows: repeat(var(--weeks), minmax(140px, auto)); }
  }
</style>
