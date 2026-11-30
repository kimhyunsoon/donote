<script lang="ts">
  import type { Snippet } from 'svelte';
  import { iconOf, labelOf, type TreeNode } from '../lib/tree';
  import DocContent from '../parts/DocContent.svelte';
  import Icon from '../parts/Icon.svelte';
  import Settings from '../parts/Settings.svelte';
  import { library } from '../stores/library.svelte';
  import { href, router } from '../stores/route.svelte';

  interface Props {
    start: Snippet;
    end: Snippet;
    onask: (path: string) => void;
  }
  let { start, end, onask }: Props = $props();

  // 대화 주소에서는 보던 문서를 그대로 보여 준다
  const view = $derived(router.current.name === 'chat' ? router.docs : router.current);
  const node = $derived(view.name === 'doc' || view.name === 'folder' ? library.find(view.path) : null);
  const crumbs = $derived.by(() => {
    if (view.name === 'calendar') return ['캘린더'];
    if (view.name === 'settings') return ['설정'];
    if (view.name === 'home') return ['문서'];
    const parts = view.path.split('/').filter(Boolean);
    return node ? [...parts.slice(0, -1), labelOf(node)] : parts.slice(0, -1);
  });
</script>

{#snippet list(nodes: TreeNode[])}
  <ul class="list">
    {#each nodes as n (n.path)}
      <li>
        <a href={href(n.type === 'folder' ? { name: 'folder', path: n.path } : { name: 'doc', path: n.path })}>
          <Icon name={iconOf(n)} size={18} />{labelOf(n)}
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

<div class="pane">
  <header>
    {@render start()}
    <div class="crumbs">
      {#each crumbs as c, i (i)}
        {#if i > 0}<span class="sep">/</span>{/if}<span>{c}</span>
      {/each}
    </div>
    {#if view.name === 'doc' && node}
      <button class="ask" onclick={() => onask(view.path)}><Icon name="edit" size={16} />이 문서에 요청</button>
    {/if}
    {@render end()}
  </header>

  <main>
    <div class="body">
      {#if view.name === 'settings'}
        <h1>설정</h1>
        <Settings />
      {:else if view.name === 'calendar'}
        <h1>캘린더</h1>
        <p class="sub">아직 일정이 없어요</p>
      {:else if view.name === 'doc'}
        <DocContent {node} />
      {:else if view.name === 'folder'}
        {#if node?.type === 'folder'}
          <h1>{node.name}</h1>
          {@render list(node.children)}
        {:else if library.state === 'ready'}
          <p class="sub">폴더를 찾을 수 없어요</p>
        {/if}
      {:else if library.state === 'ready' && library.tree.nodes.length === 0}
        <div class="empty">
          <Icon name="doc" size={40} />
          <p>아직 문서가 없어요</p>
        </div>
      {:else if library.state === 'ready'}
        <h1>문서</h1>
        {@render list(library.tree.nodes)}
      {/if}
    </div>
  </main>
</div>

<style>
  .pane { height: 100%; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 8px; height: 52px; padding: 0 12px; flex-shrink: 0; }
  .crumbs { flex: 1; min-width: 0; display: flex; gap: 6px; font-size: 0.93rem; overflow: hidden; white-space: nowrap; }
  .sep { color: var(--text-sub); }
  .ask {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 34px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    font-size: 0.9rem;
  }
  .ask:hover { background: var(--hover); }
  main { flex: 1; min-height: 0; overflow-y: auto; }
  .body { max-width: 760px; min-height: 100%; margin: 0 auto; padding: 36px 32px 80px; }
  h1 { font-size: 1.9rem; font-weight: 700; margin-bottom: 16px; }
  .list a { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 8px; border-radius: 6px; }
  .list a:hover { background: var(--hover); }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 12px; padding-top: 22vh; color: var(--text-sub); }
  @media (pointer: coarse) {
    .ask, .list a { min-height: 44px; }
  }
</style>
