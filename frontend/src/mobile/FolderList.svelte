<script lang="ts">
  import { iconOf, labelOf, type TreeNode } from '../lib/tree';
  import Icon from '../parts/Icon.svelte';
  import { library } from '../stores/library.svelte';
  import { href } from '../stores/route.svelte';
  import { search } from '../stores/search.svelte';

  interface Props {
    /** null 이면 없는 폴더 */
    nodes: TreeNode[] | null;
    root: boolean;
    onmenu: (path: string) => void;
  }
  let { nodes, root, onmenu }: Props = $props();

  const searching = $derived(root && search.active);
</script>

{#if root}
  <label class="search">
    <Icon name="search" size={18} />
    <input value={search.query} oninput={(e) => search.set(e.currentTarget.value)} type="search" placeholder="검색" aria-label="검색" enterkeyhint="search" />
  </label>
{/if}

{#if library.state === 'error'}
  <div class="note">
    <p>{library.error}</p>
    <button class="btn-line" onclick={() => void library.load()}>다시 시도</button>
  </div>
{:else if searching}
  {#if search.error || search.hits?.length === 0}
    <p class="note">{search.error || '찾는 문서가 없어요'}</p>
  {:else}
    <ul>
      {#each search.hits ?? [] as h (h.path)}
        <li>
          <a class="hit" href={href({ name: 'doc', path: h.path })}>
            <Icon name={iconOf({ type: 'doc', kind: h.kind })} size={22} />
            <span class="found"><span class="title">{h.title}</span>{#if h.snippet}<span class="snippet">{h.snippet}</span>{/if}</span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
{:else if library.state === 'ready' && nodes === null}
  <p class="note">폴더를 찾을 수 없어요</p>
{:else if library.state === 'ready' && nodes?.length === 0}
  <p class="note">아직 문서가 없어요</p>
{:else}
  <ul>
    {#each nodes ?? [] as n (n.path)}
      <li>
        <a href={href(n.type === 'folder' ? { name: 'folder', path: n.path } : { name: 'doc', path: n.path })}>
          <Icon name={iconOf(n)} size={22} /><span>{labelOf(n)}</span>
          {#if n.type === 'folder'}<Icon name="chevron" size={18} />{/if}
        </a>
        {#if n.type === 'doc'}
          <button aria-label="{n.title} 메뉴" onclick={() => onmenu(n.path)}><Icon name="more" /></button>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    margin: 4px 16px 8px;
    padding: 0 14px;
    border-radius: 12px;
    background: var(--hover);
    color: var(--text-sub);
  }
  .search:focus-within { box-shadow: 0 0 0 2px var(--focus); }
  .search input { flex: 1; min-width: 0; height: 44px; border: 0; background: none; outline: none; color: var(--text); }
  .note { padding: 22vh 20px 0; text-align: center; color: var(--text-sub); }
  .note button { margin-top: 14px; color: var(--text); }
  li { display: flex; align-items: center; border-bottom: 1px solid var(--border); margin: 0 16px; }
  a { flex: 1; min-width: 0; min-height: 56px; display: flex; align-items: center; gap: 14px; }
  a span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 1.07rem; }
  .hit { padding: 8px 0; }
  .found { white-space: normal; }
  .title { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .snippet { display: block; font-size: 0.87rem; line-height: 1.4; color: var(--text-sub); white-space: normal; max-height: 2.8em; overflow: hidden; }
  li button { width: 48px; height: 56px; display: grid; place-items: center; color: var(--text-sub); }
</style>
