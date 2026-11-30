<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { MdDoc } from '../lib/doc';
  import { iconOf, labelOf, type TreeNode } from '../lib/tree';
  import { pickFiles } from '../lib/upload';
  import DocContent from '../parts/DocContent.svelte';
  import Icon from '../parts/Icon.svelte';
  import Markdown from '../parts/Markdown.svelte';
  import Settings from '../parts/Settings.svelte';
  import { uploadToDoc } from '../stores/attach';
  import { calendar } from '../stores/calendar.svelte';
  import { docs } from '../stores/docs.svelte';
  import { library } from '../stores/library.svelte';
  import { href, router } from '../stores/route.svelte';
  import { tableView } from '../stores/table-view.svelte';
  import CalendarDoc from './CalendarDoc.svelte';
  import CalendarView from './CalendarView.svelte';
  import DocDrop from './DocDrop.svelte';
  import TableDocView from './TableDocView.svelte';

  interface Props {
    start: Snippet;
    end: Snippet;
    onask: (path: string) => void;
  }
  let { start, end, onask }: Props = $props();

  // 대화 주소에서는 보던 문서를 그대로 보여 준다
  const view = $derived(router.current.name === 'chat' ? router.docs : router.current);
  const node = $derived(view.name === 'doc' || view.name === 'folder' ? library.find(view.path) : null);
  // 표와 달력은 남는 자리를 다 쓰고 안에서만 스크롤한다
  const full = $derived(
    view.name === 'calendar' || (view.name === 'doc' && docs.doc !== null && docs.doc.kind !== 'md' && docs.doc.data !== null),
  );
  const md = $derived(view.name === 'doc' && docs.doc?.kind === 'md' ? docs.doc : null);
  const table = $derived(view.name === 'doc' && docs.doc?.kind === 'table' ? docs.doc : null);
  const tableState = $derived(table ? tableView(table.path) : null);
  const views = $derived(table && tableState ? tableState.views(table) : []);
  const crumbs = $derived.by(() => {
    if (view.name === 'calendar') return ['캘린더'];
    if (view.name === 'settings') return ['설정'];
    if (view.name === 'home') return ['문서'];
    const parts = view.path.split('/').filter(Boolean);
    return node ? [...parts.slice(0, -1), labelOf(node)] : parts.slice(0, -1);
  });

  async function attach(doc: MdDoc): Promise<void> {
    await uploadToDoc(doc, null, await pickFiles());
  }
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
    {#if tableState && views.length > 1}
      <div class="views" role="group" aria-label="보기">
        {#each views as v, i (i)}
          <button class:on={i === tableState.view} aria-pressed={i === tableState.view} onclick={() => tableState.pick(i)}>{v.name}</button>
        {/each}
      </div>
    {/if}
    {#if md}
      <button class="ask" onclick={() => void attach(md)}><Icon name="file" size={16} />파일 붙이기</button>
    {/if}
    {#if view.name === 'doc' && node}
      <button class="ask" onclick={() => onask(view.path)}><Icon name="edit" size={16} />이 문서에 요청</button>
    {/if}
    {@render end()}
  </header>

  <main>
    <div class="body" class:full class:wide={view.name === 'doc'}>
      {#if view.name === 'settings'}
        <h1>설정</h1>
        <Settings />
      {:else if view.name === 'calendar'}
        <CalendarView cal={calendar.cal} entries={calendar.entries} title="캘린더" linked error={calendar.state === 'error' ? calendar.error : ''} onretry={() => void calendar.load(true)} />
      {:else if view.name === 'doc'}
        <DocContent>
          {#snippet md(doc)}<DocDrop {doc}><Markdown {doc} /></DocDrop>{/snippet}
          {#snippet table(doc)}<TableDocView {doc} />{/snippet}
          {#snippet cal(doc)}<CalendarDoc {doc} />{/snippet}
        </DocContent>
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
  .body.wide { max-width: 1144px; }
  .body.full { max-width: none; height: 100%; min-height: 0; padding: 12px 20px 16px; }
  .views { display: flex; gap: 2px; padding: 2px; border-radius: 8px; background: var(--hover); }
  .views button { min-height: 30px; padding: 0 12px; border-radius: 6px; font-size: 0.9rem; color: var(--text-sub); }
  .views .on { background: var(--bg); color: var(--text); font-weight: 600; }
  h1 { font-size: 1.9rem; font-weight: 700; margin-bottom: 16px; }
  .list a { display: flex; align-items: center; gap: 10px; min-height: 40px; padding: 0 8px; border-radius: 6px; }
  .list a:hover { background: var(--hover); }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 12px; padding-top: 22vh; color: var(--text-sub); }
  @media (pointer: coarse) {
    .ask, .list a, .views button { min-height: 44px; }
  }
</style>
