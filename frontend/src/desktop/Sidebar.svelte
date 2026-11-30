<script lang="ts">
  import { filterDocs } from '../lib/tree';
  import Icon from '../parts/Icon.svelte';
  import { library } from '../stores/library.svelte';
  import { href, router } from '../stores/route.svelte';
  import TreeItems from './TreeItems.svelte';

  let { onask }: { onask: (path: string) => void } = $props();
  let search: HTMLInputElement | undefined = $state();

  const found = $derived(library.query.trim() === '' ? null : filterDocs(library.tree.nodes, library.query));

  export function focusSearch(): void {
    search?.focus();
    search?.select();
  }
</script>

<div class="side">
  <a class="logo" href={href({ name: 'home' })}><img src="/logo-text.webp" alt="donote" height="24" /></a>
  <div class="search">
    <Icon name="search" size={16} />
    <input bind:this={search} bind:value={library.query} type="search" placeholder="검색" aria-label="검색" />
  </div>

  <nav class="items" aria-label="문서">
    {#if library.state === 'error'}
      <p class="note">{library.error}</p>
      <button class="retry" onclick={() => void library.load()}>다시 시도</button>
    {:else if found !== null}
      {#if found.length === 0}<p class="note">찾는 문서가 없어요</p>{/if}
      <TreeItems nodes={found} depth={0} {onask} />
    {:else if library.state === 'ready' && library.tree.nodes.length === 0}
      <p class="note">아직 문서가 없어요</p>
    {:else}
      <TreeItems nodes={library.tree.nodes} depth={0} {onask} />
    {/if}
  </nav>

  <div class="bottom">
    <a href={href({ name: 'calendar' })} class:on={router.current.name === 'calendar'}><Icon name="calendar" size={18} />캘린더</a>
    <a href={href({ name: 'settings' })} class:on={router.current.name === 'settings'}><Icon name="settings" size={18} />설정</a>
  </div>
</div>

<style>
  .side { height: 100%; display: flex; flex-direction: column; padding: 12px 8px; gap: 8px; }
  .logo { padding: 4px 8px; align-self: flex-start; }
  .logo img { display: block; filter: var(--logo-filter); }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    height: 36px;
    border-radius: 8px;
    background: var(--hover);
    color: var(--text-sub);
  }
  .search:focus-within { box-shadow: 0 0 0 2px var(--focus); }
  .search input { flex: 1; min-width: 0; border: 0; background: none; outline: none; font-size: 0.93rem; color: var(--text); }
  .items { flex: 1; min-height: 0; overflow-y: auto; }
  .note { padding: 8px; color: var(--text-sub); font-size: 0.9rem; }
  .retry { padding: 6px 8px; font-weight: 600; }
  .bottom { border-top: 1px solid var(--border); padding-top: 8px; display: flex; flex-direction: column; gap: 2px; }
  .bottom a { display: flex; align-items: center; gap: 10px; min-height: 34px; padding: 0 8px; border-radius: 6px; }
  .bottom a:hover { background: var(--hover); }
  .bottom a.on { background: var(--active); font-weight: 600; }
  @media (pointer: coarse) {
    .search, .bottom a, .retry { min-height: 44px; }
  }
</style>
