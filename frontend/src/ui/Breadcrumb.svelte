<script lang="ts" module>
  import type { PageIcon } from '../icons';

  export interface Crumb {
    label: string;
    /** 없으면 지금 보는 곳 */
    href?: string;
    icon?: PageIcon;
  }
</script>

<script lang="ts">
  import type { MenuItem } from '../lib/menu';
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
    /** 이보다 많으면 앞의 것은 '…' 로 줄이고 눌러서 고른다 */
    most?: number;
  }
  let { items, siblings = [], home, most = Infinity }: Props = $props();

  let here: HTMLButtonElement | undefined = $state();
  let more: HTMLButtonElement | undefined = $state();
  let open = $state<'siblings' | 'more' | null>(null);

  const hidden = $derived(items.length > most ? items.slice(0, items.length - most) : []);
  const shown = $derived(items.slice(hidden.length));
  const menu = $derived(siblings.map((c): MenuItem => ({ id: c.id, label: c.label, ...(c.icon ? { icon: c.icon } : {}), checked: c.on })));
  const folded = $derived(hidden.map((c, i): MenuItem => ({ id: String(i), label: c.label, ...(c.icon ? { icon: c.icon } : {}) })));

  function pick(id: string): void {
    open = null;
    const to = siblings.find((c) => c.id === id);
    if (to?.href && !to.on) location.hash = to.href;
  }

  function pickHidden(i: string): void {
    open = null;
    const to = hidden[Number(i)];
    if (to?.href) location.hash = to.href;
  }
</script>

<nav aria-label="경로" class:logo={home !== undefined}>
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
          <a href={c.href}>{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span></a>
        {:else if siblings.length > 1}
          <button type="button" class="here" aria-current="page" aria-haspopup="menu" aria-expanded={open === 'siblings'} bind:this={here} onclick={() => (open = open === 'siblings' ? null : 'siblings')}>{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span><Icon name="caret-down" size={14} /></button>
        {:else}
          <span class="here" aria-current="page">{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span></span>
        {/if}
      </li>
    {/each}
  </ol>
</nav>

{#if open === 'siblings' && here}
  <Popover label="같은 곳의 페이지" anchor={here} width={260} onclose={() => (open = null)}>
    <Menu label="같은 곳의 페이지" focus items={menu} onpick={pick} onclose={() => (open = null)} />
  </Popover>
{:else if open === 'more' && more}
  <Popover label="줄인 경로" anchor={more} width={260} onclose={() => (open = null)}>
    <Menu label="줄인 경로" focus items={folded} onpick={pickHidden} onclose={() => (open = null)} />
  </Popover>
{/if}

<style>
  nav { min-width: 0; }
  ol { display: flex; margin: 0; padding: 0; list-style: none; font-size: var(--fs-menu); white-space: nowrap; }
  li { display: flex; align-items: center; flex: 0 1 auto; min-width: 2.2em; }
  .first { flex-shrink: 0; min-width: 0; }
  /* 자리가 모자라면 가운데 칸부터 줄인다 */
  .last { flex-shrink: 0.4; }
  .sep { margin: 0 8px; color: var(--sub); opacity: 0.6; }
  a, .here { display: flex; align-items: center; gap: 6px; min-width: 0; min-height: var(--tap); border-radius: var(--rc); }
  a { color: var(--sub); }
  a:hover { color: var(--ink); }
  button.here { padding: 0 6px; margin: 0 -6px; transition: background-color var(--t-fast) var(--ease); }
  button.here[aria-expanded='true'] { background: var(--sel); }
  @media (hover: hover) {
    button.here:hover { background: var(--sel); }
  }
  a > span, .here > span { overflow: hidden; text-overflow: ellipsis; }
  .home, .more { flex-shrink: 0; min-width: 0; }
  .home a { padding: 0 4px; margin: 0 -4px; }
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
