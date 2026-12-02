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
  import Menu from './Menu.svelte';
  import Popover from './Popover.svelte';

  interface Props {
    items: readonly Crumb[];
    /** 지금 보는 곳과 같은 부모 아래의 곳. 둘 이상이면 지금 보는 곳을 눌러 고른다 */
    siblings?: readonly (Crumb & { id: string; on: boolean })[];
  }
  let { items, siblings = [] }: Props = $props();

  let here: HTMLButtonElement | undefined = $state();
  let open = $state(false);

  const menu = $derived(siblings.map((c): MenuItem => ({ id: c.id, label: c.label, ...(c.icon ? { icon: c.icon } : {}), checked: c.on })));

  function pick(id: string): void {
    open = false;
    const to = siblings.find((c) => c.id === id);
    if (to?.href && !to.on) location.hash = to.href;
  }
</script>

<nav aria-label="경로">
  <ol>
    {#each items as c, i (i)}
      <li class:first={i === 0} class:last={i === items.length - 1}>
        {#if i > 0}<span class="sep" aria-hidden="true">/</span>{/if}
        {#if c.href}
          <a href={c.href}>{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span></a>
        {:else if siblings.length > 1}
          <button type="button" class="here" aria-current="page" aria-haspopup="menu" aria-expanded={open} bind:this={here} onclick={() => (open = !open)}>{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span><Icon name="caret-down" size={14} /></button>
        {:else}
          <span class="here" aria-current="page">{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span></span>
        {/if}
      </li>
    {/each}
  </ol>
</nav>

{#if open && here}
  <Popover label="같은 곳의 페이지" anchor={here} width={260} onclose={() => (open = false)}>
    <Menu label="같은 곳의 페이지" focus items={menu} onpick={pick} onclose={() => (open = false)} />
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
  @media (max-width: 1023.98px) {
    ol { font-size: var(--fs-small); }
  }
</style>
