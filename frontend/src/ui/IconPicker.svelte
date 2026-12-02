<script lang="ts">
  import { onMount } from 'svelte';
  import { emojiUrl, randomEmoji } from '../icons/emoji';
  import { emoji } from '../stores/emoji.svelte';
  import Button from './Button.svelte';
  import IconGrid from './IconGrid.svelte';
  import TextField from './TextField.svelte';

  let { value, onpick }: { value: string | undefined; onpick: (icon: string) => void } = $props();

  let query = $state('');
  let group = $state(0);
  let input: HTMLInputElement | undefined = $state();
  let grid: IconGrid | undefined = $state();
  /** 찾는 말이 없으면 고른 분류의 것 */
  const icons = $derived(query.trim() !== '' ? emoji.find(query) : (emoji.byGroup[group] ?? []));

  onMount(() => {
    void emoji.load();
    // 자판이 화면을 가리는 기기에서는 찾는 칸에 서지 않는다
    if (matchMedia('(pointer: fine)').matches) input?.focus({ preventScroll: true });
  });

  function ontabkey(e: KeyboardEvent): void {
    const by = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (by === 0 || emoji.groups.length === 0) return;
    e.preventDefault();
    group = (group + by + emoji.groups.length) % emoji.groups.length;
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('[role=tab]')[group]?.focus();
  }
</script>

<TextField label="아이콘 찾기" type="search" icon="magnifying-glass" bind:value={query} bind:el={input} onkeydown={(e) => grid?.handleKey(e)} />
{#if query.trim() === ''}
  <div class="tabs" role="tablist" aria-label="분류" tabindex="-1" onkeydown={ontabkey}>
    {#each emoji.groups as g, i (g.key)}
      <button type="button" role="tab" aria-selected={i === group} aria-label={g.label} title={g.label} tabindex={i === group ? 0 : -1} class:on={i === group} onclick={() => (group = i)}><img src={emojiUrl(g.icon)} alt="" width="20" height="20" draggable="false" /></button>
    {/each}
  </div>
{/if}
<div class="list">
  {#if emoji.ready}
    <IconGrid bind:this={grid} {icons} {value} label="페이지 아이콘" {onpick} />
  {:else}
    <p class="sub wait">불러오는 중</p>
  {/if}
</div>
<div class="row">
  <Button icon="arrows-clockwise" onclick={() => onpick(randomEmoji(value))}>랜덤</Button>
</div>

<style>
  .tabs { display: flex; gap: 2px; margin-top: 8px; overflow-x: auto; scrollbar-width: none; }
  .tabs button { display: grid; place-items: center; flex: 1 0 34px; height: 34px; border-radius: var(--r); opacity: 0.55; transition: background var(--t-fast) var(--ease), opacity var(--t-fast) var(--ease); }
  .tabs .on { background: var(--sel); opacity: 1; }
  .tabs img { display: block; }
  @media (hover: hover) {
    .tabs button:hover { opacity: 1; }
  }
  .list { margin-top: 10px; }
  .wait { padding: 12px 4px; font-size: var(--fs-small); }
  .row { display: flex; gap: 10px; margin-top: 10px; }
</style>
