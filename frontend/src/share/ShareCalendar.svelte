<script lang="ts">
  import { entriesOf, groupByDay, nameOfRow } from '../lib/calendar';
  import { dateLabel } from '../lib/dates';
  import { kindOf, own, type Page, type Table } from '../lib/page';
  import CheckMark from '../parts/CheckMark.svelte';
  import Tag from '../ui/Tag.svelte';

  // 공유 화면의 캘린더는 날마다 묶은 목록이다
  let { page, table }: { page: Page; table: Table } = $props();

  const date = $derived(table.cols.find((c) => c.t === 'datetime'));
  const all = $derived(date ? entriesOf(table, table.rows, date, page) : { dated: [], undated: table.rows.map((row) => ({ row, name: nameOfRow(table, row, page) || '이름 없음' })) });
  const days = $derived([...groupByDay(all.dated)]);
  const kinds = $derived(table.cols.filter((c) => c.t === 'kind'));
  const check = $derived(table.cols.find((c) => c.t === 'check'));
</script>

{#snippet entry(row: (typeof table.rows)[number], label: string, time: string | null)}
  <li>
    {#if check}<span class="mark"><CheckMark checked={own(row, check.id) === true} label={own(row, check.id) === true ? '함' : '안 함'} /></span>{/if}
    {#if time}<span class="num sub time">{time}</span>{/if}
    <span class="name" class:off={check !== undefined && own(row, check.id) === true}>{label}</span>
    {#each kinds as k (k.id)}{@const kind = kindOf(k, own(row, k.id))}{#if kind}<Tag {kind} />{/if}{/each}
  </li>
{/snippet}

<div class="days">
  {#each days as [day, list] (day)}
    <h4 class="num">{dateLabel(day)}</h4>
    <ul>{#each list as e (e.row.id)}{@render entry(e.row, e.name, e.time)}{/each}</ul>
  {/each}
  {#if all.undated.length > 0}
    <h4>날짜 없음</h4>
    <ul>{#each all.undated as e (e.row.id)}{@render entry(e.row, e.name, null)}{/each}</ul>
  {/if}
  {#if days.length === 0 && all.undated.length === 0}<p class="sub">아직 일정이 없어요.</p>{/if}
</div>

<style>
  .days { border-top: 1px solid var(--line); }
  h4 { margin: 14px 0 4px; font-size: var(--fs-small); font-weight: 500; color: var(--sub); }
  li { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 6px 0; border-bottom: 1px solid var(--line); font-size: var(--fs-menu); }
  .mark { display: grid; place-items: center; flex-shrink: 0; }
  .time { flex-shrink: 0; }
  .name { min-width: 0; flex: 1; overflow-wrap: anywhere; }
  .off { color: var(--sub); text-decoration: line-through; }
  p { padding: 12px 0; }
</style>
