<script lang="ts" module>

  export interface Crumb {
    label: string;
    /** 없으면 지금 보는 곳 */
    href?: string;
    /** 페이지 아이콘. null 이면 빈 문서 모양 */
    emoji?: string | null;
  }
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import type { MenuItem } from '../lib/menu';
  import { router } from '../stores/route.svelte';
  import Emoji from './Emoji.svelte';
  import Icon from './Icon.svelte';
  import Logo from './Logo.svelte';
  import Menu from './Menu.svelte';
  import Popover from './Popover.svelte';

  interface Props {
    items: readonly Crumb[];
    /** 지금 보는 곳과 같은 부모 아래의 곳. 둘 이상이면 지금 보는 곳을 눌러 고른다 */
    siblings?: readonly (Crumb & { id: string; on: boolean })[];
    /** 있으면 로고로 시작하고 누르면 이 주소(홈)로 간다 */
    home?: string;
    /** 로고를 넣어 넷 칸을 넘거나 폭이 모자라면 마지막 두 칸 앞을 '…' 로 줄이고 눌러서 고른다 */
    fold?: boolean;
    /** 본문 위에 떠 있는 띠로 그린다. 줄이면 늘 띠다 */
    pill?: boolean;
    /** 있으면 지금 보는 곳을 눌러 경로를 복사한다 */
    copy?: () => void;
  }
  let { items, siblings = [], home, fold = false, pill = false, copy }: Props = $props();

  const COPY = '__copy';

  /** 줄여도 남기는 칸 */
  const KEEP = 2;
  /** 로고를 넣어 이만큼까지는 줄이지 않는다 */
  const CELLS = 4;

  let nav: HTMLElement | undefined = $state();
  let room: HTMLElement | undefined = $state();
  let here: HTMLButtonElement | undefined = $state();
  let more: HTMLButtonElement | undefined = $state();
  let open = $state<'siblings' | 'more' | null>(null);
  /** 다 보이면 이름이 잘린다 */
  let tight = $state(false);

  const cells = $derived(items.length + (home === undefined ? 0 : 1));
  const folding = $derived(fold && items.length > KEEP && (cells > CELLS || tight));
  const hidden = $derived(folding ? items.slice(0, items.length - KEEP) : []);
  const shown = $derived(items.slice(hidden.length));
  const others = $derived(siblings.length > 1 ? siblings : []);
  const menu = $derived([
    ...(copy ? [{ id: COPY, label: '경로 복사', icon: 'copy' as const }] : []),
    ...others.map((c): MenuItem => ({ id: c.id, label: c.label, ...(c.emoji !== undefined ? { emoji: c.emoji } : {}), checked: c.on })),
  ]);
  const folded = $derived(hidden.map((c, i): MenuItem => ({ id: String(i), label: c.label, ...(c.emoji !== undefined ? { emoji: c.emoji } : {}) })));

  function pick(id: string): void {
    open = null;
    if (id === COPY) return copy?.();
    const to = siblings.find((c) => c.id === id);
    if (to?.href && !to.on) router.open(to.href);
  }

  // 폭이 바뀌거나 경로가 바뀌면 다 보였을 때 잘리는지 다시 잰다
  async function measure(): Promise<void> {
    if (!fold || !nav) return;
    tight = false;
    await tick();
    tight = [...nav.querySelectorAll<HTMLElement>('li > a > span, li > .here > span')].some((s) => s.scrollWidth > s.clientWidth + 1);
  }

  $effect(() => {
    void items;
    if (!fold || !room) return;
    let width = -1;
    const watch = new ResizeObserver(([e]) => {
      if (!e || e.contentRect.width === width) return;
      width = e.contentRect.width;
      void measure();
    });
    watch.observe(room);
    return () => watch.disconnect();
  });

  function pickHidden(i: string): void {
    open = null;
    const to = hidden[Number(i)];
    if (to?.href) router.open(to.href);
  }
</script>

<!-- 줄일 때는 남은 폭(room)으로 재고, 경로는 그 안에서 글만큼의 떠 있는 띠다 -->
<div class="room" class:wide={fold} bind:this={room}>
<nav aria-label="경로" class:logo={home !== undefined} class:pill={fold || pill} bind:this={nav}>
  <ol>
    {#if home !== undefined}
      <li class="home"><a href={home} aria-label="donote 홈"><Logo size={24} word={false} /></a></li>
    {/if}
    {#if hidden.length > 0}
      <li class="more">
        <span class="sep" aria-hidden="true">/</span>
        <button type="button" class="fold" aria-label="줄인 경로 {hidden.length}개" aria-haspopup="menu" aria-expanded={open === 'more'} bind:this={more} onclick={() => (open = open === 'more' ? null : 'more')}>…</button>
      </li>
    {/if}
    {#each shown as c, i (i)}
      <li class:first={i === 0 && home === undefined} class:last={i === shown.length - 1}>
        {#if i > 0 || home !== undefined}<span class="sep" aria-hidden="true">/</span>{/if}
        {#if c.href}
          <a href={c.href}>{#if c.emoji !== undefined}<Emoji of={c.emoji} size={17} />{/if}<span>{c.label}</span></a>
        {:else if menu.length > 0}
          <button type="button" class="here" aria-current="page" aria-haspopup="menu" aria-expanded={open === 'siblings'} bind:this={here} onclick={() => (open = open === 'siblings' ? null : 'siblings')}>{#if c.emoji !== undefined}<Emoji of={c.emoji} size={17} />{/if}<span>{c.label}</span><Icon name="caret-down" size={14} /></button>
        {:else}
          <span class="here" aria-current="page">{#if c.emoji !== undefined}<Emoji of={c.emoji} size={17} />{/if}<span>{c.label}</span></span>
        {/if}
      </li>
    {/each}
  </ol>
</nav>
</div>

{#if open === 'siblings' && here}
  <Popover label="이 페이지" anchor={here} width={260} onclose={() => (open = null)}>
    <Menu label="이 페이지" focus items={menu} onpick={pick} onclose={() => (open = null)} />
  </Popover>
{:else if open === 'more' && more}
  <Popover label="줄인 경로" anchor={more} width={260} onclose={() => (open = null)}>
    <Menu label="줄인 경로" focus items={folded} onpick={pickHidden} onclose={() => (open = null)} />
  </Popover>
{/if}

<style>
  .room, nav { min-width: 0; }
  .room { display: contents; }
  /* 줄일지는 남은 폭으로 정하므로 그 폭은 글에 따라 바뀌지 않는다 */
  .room.wide { display: flex; flex: 1; }
  .pill {
    display: flex;
    align-items: center;
    max-width: 100%;
    min-height: 44px;
    padding: 0 14px 0 10px;
    border: 1px solid var(--line);
    border-radius: 22px;
    background: color-mix(in srgb, var(--raise) 84%, transparent);
    -webkit-backdrop-filter: blur(14px);
    backdrop-filter: blur(14px);
    box-shadow: var(--shadow);
  }
  .pill ol { min-width: 0; }
  /* 띠 안의 누르는 칸은 띠 가장자리에 닿지 않는 작은 둥근 강조로 보인다 */
  .pill button.here, .pill .fold { position: relative; min-height: 32px; border-radius: 16px; }
  .pill button.here { padding: 0 8px; margin: 0 -8px; }
  .pill .first button.here { margin-left: -4px; }
  .pill button.here::before, .pill .fold::before { content: ''; position: absolute; inset: -6px 0; }
  ol { display: flex; margin: 0; padding: 0; list-style: none; font-size: var(--fs-menu); white-space: nowrap; }
  li { display: flex; align-items: center; flex: 0 1 auto; min-width: 2.2em; }
  .first { flex-shrink: 0; min-width: 0; }
  /* 자리가 모자라면 가운데 칸부터 줄인다 */
  .last { flex-shrink: 0.4; }
  .sep { margin: 0 8px; color: var(--sub); opacity: 0.6; }
  a, .here { display: flex; align-items: center; gap: 6px; min-width: 0; min-height: var(--tap); border-radius: var(--rc); }
  a { color: var(--sub); transition: color var(--t-fast) var(--ease); }
  a:hover { color: var(--ink); }
  button.here { padding: 0 6px; margin: 0 -6px; transition: background-color var(--t-fast) var(--ease); }
  button.here[aria-expanded='true'] { background: var(--sel); }
  @media (hover: hover) {
    button.here:hover { background: var(--sel); }
  }
  a > span, .here > span { overflow: hidden; text-overflow: ellipsis; }
  .home, .more { flex-shrink: 0; min-width: 0; }
  /* 홈 로고는 홈 화면의 로고와 같은 자리와 색이다 */
  .home a { padding: 0 4px; margin: 0 -4px; color: var(--ink); }
  .pill.logo { padding-left: 12px; }
  .fold { display: grid; place-items: center; min-width: var(--tap); min-height: var(--tap); margin: 0 -8px; border-radius: var(--rc); color: var(--sub); transition: background-color var(--t-fast) var(--ease); }
  .fold[aria-expanded='true'] { background: var(--sel); }
  @media (hover: hover) {
    .fold:hover { background: var(--sel); color: var(--ink); }
  }
  @media (max-width: 1023.98px) {
    ol { font-size: var(--fs-small); }
    .logo ol { font-size: var(--fs); }
  }
</style>
