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
  import Icon from './Icon.svelte';

  let { items }: { items: readonly Crumb[] } = $props();
</script>

<nav aria-label="경로">
  <ol>
    {#each items as c, i (i)}
      <li class:first={i === 0} class:last={i === items.length - 1}>
        {#if i > 0}<span class="sep" aria-hidden="true">/</span>{/if}
        {#if c.href}
          <a href={c.href}>{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span></a>
        {:else}
          <span class="here" aria-current="page">{#if c.icon}<Icon name={c.icon} size={17} />{/if}<span>{c.label}</span></span>
        {/if}
      </li>
    {/each}
  </ol>
</nav>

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
  a > span, .here > span { overflow: hidden; text-overflow: ellipsis; }
  @media (max-width: 1023.98px) {
    ol { font-size: var(--fs-small); }
  }
</style>
