<script lang="ts">
  import { onMount } from 'svelte';
  import type { MenuItem } from '../lib/menu';
  import Emoji from './Emoji.svelte';
  import Icon from './Icon.svelte';
  import Tag from './Tag.svelte';

  interface Props {
    label: string;
    items: readonly MenuItem[];
    /** 위에 작게 보이는 제목 */
    cap?: string;
    /** 글을 쓰는 중에 뜬 메뉴는 초점을 가져가지 않고 handleKey 로 키를 받는다 */
    focus?: boolean;
    empty?: string;
    onpick: (id: string) => void;
    onclose?: () => void;
  }
  let { label, items, cap, focus = false, empty = '', onpick, onclose }: Props = $props();

  const uid = $props.id();
  let root: HTMLElement | undefined = $state();
  let wanted = $state(0);
  const active = $derived(Math.min(wanted, items.length - 1));

  onMount(() => {
    if (focus) root?.focus({ preventScroll: true });
  });

  /** 메뉴가 쓴 키면 true */
  export function handleKey(e: KeyboardEvent): boolean {
    // 한글 조합 중의 엔터는 글자를 끝내는 키다
    if (e.isComposing) return false;
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (step !== 0 && items.length > 0) {
      wanted = (active + step + items.length) % items.length;
      root?.querySelectorAll('button')[wanted]?.scrollIntoView({ block: 'nearest' });
    } else if (e.key === 'Enter' && !e.ctrlKey && !e.shiftKey && items[active]) {
      onpick(items[active].id);
    } else if (e.key === 'Escape' && onclose) {
      onclose();
    } else {
      return false;
    }
    e.preventDefault();
    e.stopPropagation();
    return true;
  }
</script>

<div
  class="menu"
  role="menu"
  tabindex="-1"
  aria-label={label}
  aria-activedescendant={active >= 0 ? `${uid}-${active}` : undefined}
  bind:this={root}
  onkeydown={(e) => handleKey(e)}
>
  {#if cap}<div class="cap">{cap}</div>{/if}
  {#each items as item, i (item.id)}
    <!-- 눌러도 글을 쓰던 자리의 초점을 잃지 않는다 -->
    <button
      type="button"
      role="menuitem"
      tabindex="-1"
      id="{uid}-{i}"
      class:on={i === active}
      class:danger={item.danger}
      onmousedown={(e) => e.preventDefault()}
      onpointermove={() => (wanted = i)}
      onclick={() => onpick(item.id)}
    >
      {#if item.image}<img src={item.image} alt="" loading="lazy" draggable="false" onerror={(e) => (e.currentTarget as HTMLElement).style.setProperty('visibility', 'hidden')} />{:else if item.emoji !== undefined}<Emoji of={item.emoji} />{:else if item.icon}<Icon name={item.icon} />{/if}
      <span class="name">{#if item.color}<Tag kind={{ name: item.label, color: item.color }} />{:else}{item.label}{/if}{#if item.under}<span class="under">{item.under}</span>{/if}</span>
      {#if item.checked}<Icon name="check" size={17} />{/if}
      {#if item.key}<span class="key">{item.key}</span>{:else if item.end}<span class="end num">{item.end}</span>{/if}
    </button>
  {:else}
    {#if empty}<p class="empty">{empty}</p>{/if}
  {/each}
</div>

<style>
  .menu { outline: none; }
  button { width: 100%; display: flex; align-items: center; gap: 12px; padding: 8px 10px; border-radius: var(--r); min-height: var(--tap); font-size: var(--fs-menu); text-align: left; }
  .on { background: var(--sel); }
  .danger { color: var(--danger); }
  .name { flex: 1; min-width: 0; }
  img { width: 30px; height: 30px; margin: -3px -5px; border-radius: var(--rc); object-fit: cover; background: var(--panel); flex-shrink: 0; }
  .under { display: block; margin-top: 2px; text-align: right; color: var(--sub); font-size: var(--fs-small); overflow-wrap: anywhere; }
  .end { color: var(--sub); font-size: var(--fs-small); white-space: nowrap; }
  .empty { padding: 8px 10px; color: var(--sub); font-size: var(--fs-menu); }
  /* 마우스를 올린 항목만 옅게 바뀐다. 키보드로 고른 항목은 바로 바뀐다 */
  @media (hover: hover) {
    button:hover { transition: background-color var(--t-fast) var(--ease); }
  }
  /* 단축키는 키보드가 없는 터치 기기에서 보이지 않는다 */
  @media (hover: none) and (pointer: coarse) {
    .key { display: none; }
  }
</style>
