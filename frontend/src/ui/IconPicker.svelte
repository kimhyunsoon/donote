<script lang="ts">
  import { onMount } from 'svelte';
  import { findIcons, randomIcon, type PageIcon } from '../icons';
  import Button from './Button.svelte';
  import IconGrid from './IconGrid.svelte';
  import TextField from './TextField.svelte';

  let { value, onpick }: { value: PageIcon | undefined; onpick: (icon: PageIcon) => void } = $props();

  let query = $state('');
  let input: HTMLInputElement | undefined = $state();
  let grid: IconGrid | undefined = $state();
  const icons = $derived(findIcons(query));

  // 자판이 화면을 가리는 기기에서는 찾는 칸에 서지 않는다
  onMount(() => {
    if (matchMedia('(pointer: fine)').matches) input?.focus({ preventScroll: true });
  });
</script>

<TextField label="아이콘 찾기" type="search" icon="magnifying-glass" bind:value={query} bind:el={input} onkeydown={(e) => grid?.handleKey(e)} />
<div class="list"><IconGrid bind:this={grid} {icons} {value} label="페이지 아이콘" {onpick} /></div>
<div class="row">
  <Button icon="arrows-clockwise" onclick={() => onpick(randomIcon(value))}>랜덤</Button>
</div>

<style>
  .list { margin-top: 10px; }
  .row { display: flex; gap: 10px; margin-top: 10px; }
</style>
