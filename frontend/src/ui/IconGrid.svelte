<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { emojiUrl } from '../icons/emoji';
  import { emoji } from '../stores/emoji.svelte';

  interface Props {
    /** 이모지 이름 */
    icons: readonly string[];
    label: string;
    /** 지금 쓰고 있는 것 */
    value?: string;
    onpick: (icon: string) => void;
  }
  let { icons, label, value, onpick }: Props = $props();

  const COLS = 8;
  let active = $state(0);
  let grid: HTMLElement | undefined = $state();

  // 찾는 말이나 분류가 바뀌면 처음 것을 고르고 맨 위로 간다
  $effect.pre(() => {
    void icons;
    untrack(() => {
      active = 0;
      if (grid) grid.scrollTop = 0;
    });
  });

  const shown = $derived(icons[active] ?? icons[0]);

  /** 화살표와 엔터. 쓴 키면 true */
  export function handleKey(e: KeyboardEvent): boolean {
    if (e.isComposing || e.altKey || e.ctrlKey || e.metaKey || icons.length === 0) return false;
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -COLS, ArrowDown: COLS }[e.key];
    if (by !== undefined) {
      const next = active + by;
      active = next < 0 || next >= icons.length ? (by === COLS || by === -COLS ? active : (next + icons.length) % icons.length) : next;
      void tick().then(() => grid?.children[active]?.scrollIntoView({ block: 'nearest' }));
    } else if (e.key === 'Enter' && shown) onpick(shown);
    else return false;
    e.preventDefault();
    return true;
  }
</script>

<p class="name" aria-live="polite">{shown ? emoji.label(shown) : '찾는 것이 없어요.'}</p>
<div class="grid" role="listbox" aria-label={label} bind:this={grid}>
  {#each icons as name, i (name)}
    {@const title = emoji.label(name)}
    <button type="button" role="option" tabindex="-1" class:on={name === value} class:active={i === active} aria-selected={i === active} aria-label={title} {title} onmousedown={(e) => e.preventDefault()} onpointermove={() => (active = i)} onclick={() => onpick(name)}
      ><img src={emojiUrl(name)} alt="" width="26" height="26" loading="lazy" draggable="false" /></button
    >
  {/each}
</div>

<style>
  .name { min-height: 1.65em; margin: 0 4px 6px; color: var(--sub); font-size: var(--fs-small); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grid { display: grid; grid-template-columns: repeat(8, minmax(0, 1fr)); gap: 4px; max-height: 236px; overflow-y: auto; overscroll-behavior: contain; }
  .grid button { display: grid; place-items: center; height: 42px; border-radius: var(--r); transition: background var(--t-fast) var(--ease); }
  img { display: block; }
  .on { box-shadow: inset 0 0 0 1.5px var(--line); }
  .active { background: var(--sel); }
</style>
