<script lang="ts">
  import { untrack } from 'svelte';
  import { entriesOf, firstMonth, groupByDay } from '../lib/calendar';
  import { addMonths, dateLabel, dayNum, monthGrid, monthLabel, monthOf, sameMonth, today, WEEKDAYS } from '../lib/dates';
  import { labelOf, type Page, type Row, type Table } from '../lib/page';
  import { dateColOf, type TableLook } from '../lib/table-view';
  import Button from '../ui/Button.svelte';
  import RowCards from './RowCards.svelte';

  interface Props {
    page: Page;
    table: Table;
    look: TableLook;
    rows: readonly Row[];
    oncheck: ((row: string, col: string, on: boolean) => void) | undefined;
  }
  let { page, table, look, rows, oncheck }: Props = $props();

  const DOTS = 3;
  const now = today();

  const date = $derived(dateColOf(table, look));
  const all = $derived(date ? entriesOf(table, rows, date, page) : { dated: [], undated: [] });
  let month = $state.raw(untrack(() => firstMonth(all.dated, now)));
  /** 고른 날. 없으면 그 달을 모두 보인다 */
  let day = $state<string | null>(null);
  const days = $derived(monthGrid(month));
  const byDay = $derived(groupByDay(all.dated));
  const shown = $derived([...byDay].filter(([d]) => (day === null ? sameMonth(monthOf(d), month) : d === day)));

  function go(by: number): void {
    month = addMonths(month, by);
    day = null;
  }

  function pick(d: string): void {
    day = day === d ? null : d;
    if (!sameMonth(monthOf(d), month)) month = monthOf(d);
  }
</script>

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
    {@const list = byDay.get(d) ?? []}
    <button
      type="button"
      class:out={!sameMonth(monthOf(d), month)}
      class:on={d === day}
      class:now={d === now}
      aria-label="{dateLabel(d)}{list.length > 0 ? `, ${list.length}개` : ''}"
      aria-pressed={d === day}
      onclick={() => pick(d)}
    >
      <span class="no">{dayNum(d)}</span>
      <span class="dots">{#each list.slice(0, DOTS) as e (e.row.id)}<i class="g{e.color}" class:done={e.done}></i>{/each}{#if list.length > DOTS}<span class="more">+</span>{/if}</span>
    </button>
  {/each}
</div>
{#each shown as [d, list] (d)}
  <h3 class="num">{dateLabel(d)}</h3>
  <RowCards {page} {table} rows={list.map((e) => e.row)} {oncheck} />
{:else}
  <p class="sub none">{day === null ? '이 달에는 없어요' : '이날에는 없어요'}</p>
{/each}
{#if all.undated.length > 0 && day === null}
  <h3>{date ? labelOf(date) : '일시'} 없음</h3>
  <RowCards {page} {table} rows={all.undated.map((e) => e.row)} {oncheck} />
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
  .on { background: var(--sel); }
  .dots { display: flex; align-items: center; gap: 3px; height: 8px; }
  i { width: 7px; height: 7px; border-radius: 50%; box-shadow: inset 0 0 0 1px rgba(20, 21, 22, 0.16); }
  .done { opacity: 0.5; }
  .more { color: var(--sub); font-size: var(--fs-tiny); line-height: 8px; }
  h3 { margin: 18px 0 8px; color: var(--sub); font-size: var(--fs-small); }
  .none { margin-top: 18px; }
</style>
