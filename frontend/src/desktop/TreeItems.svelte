<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity';
  import { iconOf, labelOf, type TreeNode } from '../lib/tree';
  import Icon from '../parts/Icon.svelte';
  import { href, router } from '../stores/route.svelte';
  import TreeItems from './TreeItems.svelte';

  interface Props {
    nodes: TreeNode[];
    depth: number;
    onask: (path: string) => void;
  }
  let { nodes, depth, onask }: Props = $props();

  const closed = new SvelteSet<string>();
  let menu = $state<string | null>(null);

  const current = $derived(
    router.docs.name !== 'home' && router.current.name === router.docs.name ? router.docs.path : null,
  );

  function toggle(path: string): void {
    if (!closed.delete(path)) closed.add(path);
  }

  function onfocusout(e: FocusEvent): void {
    if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node | null)) menu = null;
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && menu !== null) {
      e.preventDefault();
      menu = null;
    }
  }
</script>

<ul>
  {#each nodes as n (n.path)}
    <li>
      <div class="row" class:on={current === n.path} style:padding-left="{depth * 14}px">
        {#if n.type === 'folder'}
          <button
            class="twist"
            class:open={!closed.has(n.path)}
            aria-label="{n.name} 펼치기"
            aria-expanded={!closed.has(n.path)}
            onclick={() => toggle(n.path)}><Icon name="chevron" size={14} /></button>
        {:else}
          <span class="twist"></span>
        {/if}
        <a href={href(n.type === 'folder' ? { name: 'folder', path: n.path } : { name: 'doc', path: n.path })}>
          <Icon name={iconOf(n)} size={17} /><span>{labelOf(n)}</span>
        </a>
        {#if n.type === 'doc'}
          <div class="more" {onfocusout} {onkeydown} role="presentation">
            <button
              class="dots"
              aria-label="{n.title} 메뉴"
              aria-expanded={menu === n.path}
              onclick={() => (menu = menu === n.path ? null : n.path)}><Icon name="more" size={16} /></button>
            {#if menu === n.path}
              <div class="menu">
                <button
                  onclick={() => {
                    menu = null;
                    onask(n.path);
                  }}>이 문서에 요청하기</button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
      {#if n.type === 'folder' && !closed.has(n.path)}
        <TreeItems nodes={n.children} depth={depth + 1} {onask} />
      {/if}
    </li>
  {/each}
</ul>

<style>
  .row { position: relative; display: flex; align-items: center; min-height: 32px; border-radius: 6px; }
  .row:hover { background: var(--hover); }
  .row.on { background: var(--active); font-weight: 600; }
  .twist { width: 24px; height: 32px; display: grid; place-items: center; flex-shrink: 0; color: var(--text-sub); }
  .twist.open :global(svg) { transform: rotate(90deg); }
  a { flex: 1; min-width: 0; min-height: 32px; display: flex; align-items: center; gap: 8px; }
  a span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .more { position: relative; }
  .dots { width: 28px; height: 32px; display: grid; place-items: center; color: var(--text-sub); }
  .menu {
    position: absolute;
    right: 0;
    top: 100%;
    z-index: 30;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--bg);
    box-shadow: var(--shadow);
    font-weight: 400;
  }
  .menu button { white-space: nowrap; min-height: 40px; padding: 0 12px; border-radius: 6px; }
  .menu button:hover { background: var(--hover); }
  @media (pointer: coarse) {
    .row, a, .twist, .dots, .menu button { min-height: 44px; }
    .twist, .dots { width: 44px; }
  }
</style>
