<script lang="ts">
  import { addMonths, dateLabel, dayNum, firstDay, monthGrid, monthLabel, monthOf, sameMonth, today, WEEKDAYS } from '../lib/dates';
  import { untrack } from 'svelte';
  import Button from './Button.svelte';

  interface Props {
    /** 고른 날. 없으면 빈 글 */
    value: string;
    onpick: (day: string) => void;
  }
  let { value, onpick }: Props = $props();

  const now = today();
  let month = $state.raw(untrack(() => monthOf(value || now)));
  const days = $derived(monthGrid(month));

  // 바깥에서 다른 달의 날을 고르면 그 달을 보인다
  $effect(() => {
    if (value) month = monthOf(value);
  });
</script>

<div class="picker">
  <div class="head">
    <b class="num grow" aria-live="polite">{monthLabel(month)}</b>
    <Button small variant="ghost" onclick={() => onpick(now)}>오늘</Button>
    <Button small variant="ghost" icon="caret-left" aria-label="이전 달" onclick={() => (month = addMonths(month, -1))} />
    <Button small variant="ghost" icon="caret-right" aria-label="다음 달" onclick={() => (month = addMonths(month, 1))} />
  </div>
  <div class="grid num" role="group" aria-label={monthLabel(month)}>
    {#each WEEKDAYS as w (w)}<span class="w">{w}</span>{/each}
    {#each days as d (d)}
      <button
        type="button"
        class:out={!sameMonth(monthOf(d), monthOf(firstDay(month)))}
        class:now={d === now}
        class:on={d === value}
        aria-label={dateLabel(d)}
        aria-pressed={d === value}
        onclick={() => onpick(d)}>{dayNum(d)}</button
      >
    {/each}
  </div>
</div>

<style>
  .head { display: flex; align-items: center; padding-left: 10px; margin-bottom: 4px; }
  b { font-weight: 600; }
  .grid { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); font-size: var(--fs-small); }
  .w { display: grid; place-items: center; height: 30px; color: var(--sub); font-size: var(--fs-tiny); }
  button { position: relative; height: max(36px, calc(var(--tap) - 4px)); border-radius: var(--r); }
  .out { color: var(--sub); }
  .now { font-weight: 600; }
  .now::after { content: ''; position: absolute; left: 50%; bottom: 4px; width: 4px; height: 4px; margin-left: -2px; border-radius: 50%; background: currentColor; }
  .on { background: var(--acc); color: var(--on); font-weight: 600; }
  @media (hover: hover) {
    button:hover:not(.on) { background: var(--sel); }
  }
</style>
