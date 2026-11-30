<script lang="ts">
  import { dayOf, spanLabel, timeOf } from '../lib/dates';
  import { isOver, type CalEntry } from '../lib/events';

  let { entry, onpick }: { entry: CalEntry; onpick: () => void } = $props();

  const long = $derived(entry.end !== undefined && dayOf(entry.end) !== dayOf(entry.start));
  const when = $derived.by(() => {
    if (long) return spanLabel(entry.start, entry.end);
    const start = timeOf(entry.start);
    if (start === null) return '종일';
    const end = entry.end && timeOf(entry.end);
    return end ? `${start} ~ ${end}` : start;
  });
  const sub = $derived([entry.status, entry.place, entry.column, entry.doc].filter(Boolean).join(', '));
</script>

<button onclick={onpick}>
  <span class="bar" class:over={isOver(entry)}></span>
  <span class="body">
    <span class="when">{when}</span>
    <span class="title" class:over={isOver(entry)}>{entry.title}</span>
    {#if sub}<span class="sub">{sub}</span>{/if}
  </span>
</button>

<style>
  button { display: flex; gap: 12px; width: 100%; min-height: 56px; padding: 8px 4px; text-align: left; border-radius: 8px; }
  button:hover { background: var(--hover); }
  .bar { width: 4px; flex-shrink: 0; border-radius: 2px; background: var(--event); }
  .bar.over { background: var(--border); }
  .body { min-width: 0; display: flex; flex-direction: column; }
  .when { font-size: 0.83rem; color: var(--text-sub); font-variant-numeric: tabular-nums; }
  .title { font-weight: 600; overflow-wrap: anywhere; }
  .title.over { color: var(--text-sub); text-decoration: line-through; }
  .sub { font-size: 0.87rem; overflow-wrap: anywhere; }
</style>
