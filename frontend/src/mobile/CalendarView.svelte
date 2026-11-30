<script lang="ts">
  import { dayLabel, dayNum, monthGrid, monthLabel, monthOf, sameMonth, today, WEEKDAYS } from '../lib/dates';
  import type { Column, TableDoc } from '../lib/doc';
  import { byDay, isOver, type CalEntry } from '../lib/events';
  import EventDetail from '../parts/EventDetail.svelte';
  import EventLine from '../parts/EventLine.svelte';
  import Icon from '../parts/Icon.svelte';
  import { addToCell } from '../stores/attach';
  import type { CalState } from '../stores/calendar.svelte';
  import Sheet from './Sheet.svelte';
  import UploadSheet from './UploadSheet.svelte';

  interface Props {
    cal: CalState;
    entries: CalEntry[];
    table?: TableDoc;
    linked?: boolean;
    error?: string;
    onretry?: () => void;
  }
  let { cal, entries, table, linked = false, error = '', onretry }: Props = $props();

  const days = $derived(monthGrid(cal.month));
  const map = $derived(byDay(entries, days[0] ?? '', days.at(-1) ?? ''));
  const open = $derived(entries.find((e) => e.key === cal.open) ?? null);
  const list = $derived(map.get(cal.day) ?? []);
  const now = today();

  let attaching = $state.raw<{ table: TableDoc; rowId: string; column: Column } | null>(null);
</script>

<div class="head">
  <button class="tool" aria-label="이전 달" onclick={() => cal.move(-1)}><Icon name="back" /></button>
  <h2>{monthLabel(cal.month)}</h2>
  <button class="tool" aria-label="다음 달" onclick={() => cal.move(1)}><Icon name="chevron" /></button>
  <button class="today" onclick={() => cal.goToday()}>오늘</button>
</div>
<div class="grid" role="group" aria-label={monthLabel(cal.month)}>
  {#each WEEKDAYS as w (w)}<span class="weekday">{w}</span>{/each}
  {#each days as d (d)}
    {@const items = map.get(d) ?? []}
    <button
      class="day"
      class:out={!sameMonth(monthOf(d), cal.month)}
      class:picked={d === cal.day}
      class:now={d === now}
      aria-label="{dayLabel(d)}{items.length > 0 ? `, 일정 ${items.length}개` : ''}"
      aria-pressed={d === cal.day}
      onclick={() => cal.pick(d)}
    >
      <span class="num">{dayNum(d)}</span>
      <span class="dots">{#each items.slice(0, 3) as e (e.key)}<i class:over={isOver(e)}></i>{/each}</span>
    </button>
  {/each}
</div>
<section>
  <h3>{dayLabel(cal.day)}</h3>
  {#if error}
    <p class="sub">{error}</p>
    <button class="btn-line" onclick={onretry}>다시 시도</button>
  {:else}
    {#each list as e (e.key)}
      <EventLine entry={e} onpick={() => cal.show(e)} />
    {:else}
      <p class="sub">일정이 없어요</p>
    {/each}
  {/if}
</section>

{#if open}
  <Sheet title={open.title} onclosed={() => (cal.open = null)}>
    <EventDetail entry={open} {table} {linked} onattach={(t, rowId, column) => (attaching = { table: t, rowId, column })} />
  </Sheet>
{/if}
{#if attaching}
  {@const at = attaching}
  <UploadSheet title={at.column.label} onuploaded={(list) => addToCell(at.table, at.rowId, at.column.key, list)} onclosed={() => (attaching = null)} />
{/if}

<style>
  .head { display: flex; align-items: center; gap: 2px; margin: 0 -10px 4px; }
  h2 { font-size: 1.13rem; font-weight: 700; min-width: 116px; text-align: center; }
  .tool { width: 44px; height: 44px; display: grid; place-items: center; color: var(--text-sub); }
  .today { margin: 0 10px 0 auto; min-height: 44px; padding: 0 16px; border: 1px solid var(--border); border-radius: 22px; }
  .grid { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); max-width: 560px; margin: 0 auto; }
  .weekday { text-align: center; font-size: 0.8rem; color: var(--text-sub); }
  .day { min-height: 48px; display: flex; flex-direction: column; align-items: center; gap: 2px; padding-top: 3px; }
  .num { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 50%; font-variant-numeric: tabular-nums; }
  .now .num { font-weight: 700; box-shadow: inset 0 0 0 1.5px var(--text); }
  .picked .num { background: var(--solid); color: var(--on-solid); }
  .out .num { color: var(--text-sub); opacity: 0.6; }
  .out.picked .num { color: var(--on-solid); opacity: 1; }
  .dots { display: flex; gap: 3px; height: 5px; }
  .dots i { width: 5px; height: 5px; border-radius: 50%; background: var(--event); }
  .dots i.over { background: color-mix(in srgb, var(--text-sub) 60%, transparent); }
  section { margin-top: 14px; padding-top: 14px; border-top: 1px solid var(--border); }
  h3 { margin: 0 0 6px; font-size: 1rem; }
  section .btn-line { margin-top: 12px; }
</style>
