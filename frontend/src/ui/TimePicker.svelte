<script lang="ts">
  import { onMount } from 'svelte';

  interface Props {
    /** `14:00`. 없으면 빈 글 */
    value: string;
    onpick: (time: string) => void;
  }
  let { value, onpick }: Props = $props();

  const two = (n: number): string => String(n).padStart(2, '0');
  const HOURS = Array.from({ length: 24 }, (_, i) => two(i));
  const MINUTES = Array.from({ length: 60 }, (_, i) => two(i));

  let root: HTMLElement | undefined = $state();

  onMount(() => {
    for (const b of root?.querySelectorAll<HTMLElement>('button.on') ?? []) {
      const list = b.parentElement;
      if (list) list.scrollTop = b.offsetTop - list.clientHeight / 2 + b.offsetHeight / 2;
    }
  });
</script>

<div class="time num" bind:this={root}>
  <div class="cap">시</div>
  <div class="cap">분</div>
  <div class="list" role="group" aria-label="시">
    {#each HOURS as h (h)}
      <button type="button" class:on={value.slice(0, 2) === h} aria-pressed={value.slice(0, 2) === h} onclick={() => onpick(`${h}:${value.slice(3, 5) || '00'}`)}>{h}</button>
    {/each}
  </div>
  <div class="list" role="group" aria-label="분">
    {#each MINUTES as m (m)}
      <button type="button" class:on={value.slice(3, 5) === m} aria-pressed={value.slice(3, 5) === m} onclick={() => onpick(`${value.slice(0, 2) || '09'}:${m}`)}>{m}</button>
    {/each}
  </div>
</div>

<style>
  .time { display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: auto minmax(0, 1fr); gap: 0 4px; height: 100%; }
  .cap { text-align: center; padding: 6px 0; }
  .list { position: relative; overflow-y: auto; overscroll-behavior: contain; scrollbar-width: none; }
  button { display: block; width: 100%; height: max(34px, calc(var(--tap) - 6px)); border-radius: var(--r); font-size: var(--fs-small); }
  .on { background: var(--acc); color: var(--on); font-weight: 600; }
  @media (hover: hover) {
    button:hover:not(.on) { background: var(--sel); }
  }
</style>
