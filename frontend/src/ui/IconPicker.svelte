<script lang="ts">
  import { PAGE_ICONS, randomIcon, type PageIcon } from '../icons';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  let { value, onpick }: { value: PageIcon | undefined; onpick: (icon: PageIcon) => void } = $props();

  const FEW = 16;
  const all = Object.keys(PAGE_ICONS) as PageIcon[];

  let open = $state(false);
  const shown = $derived(open ? all : all.slice(0, FEW));
</script>

<div class="grid" class:open role="group" aria-label="페이지 아이콘">
  {#each shown as name (name)}
    <button type="button" class:on={name === value} aria-pressed={name === value} aria-label={PAGE_ICONS[name]} title={PAGE_ICONS[name]} onclick={() => onpick(name)}><Icon {name} /></button>
  {/each}
</div>
<div class="row">
  <Button icon="arrows-clockwise" onclick={() => onpick(randomIcon(value))}>랜덤</Button>
  <Button variant="ghost" onclick={() => (open = !open)}>{open ? '접기' : '전체 보기'}</Button>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(8, minmax(0, 1fr)); gap: 4px; }
  .open { max-height: 280px; overflow-y: auto; }
  .grid button { display: grid; place-items: center; height: 42px; border-radius: var(--r); }
  .on { background: var(--sel); }
  @media (hover: hover) {
    .grid button:hover { background: var(--sel); }
  }
  .row { display: flex; gap: 10px; margin-top: 10px; }
</style>
