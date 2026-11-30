<script lang="ts">
  import { onMount } from 'svelte';
  import { edgeSwipe } from '../lib/edge-swipe';
  import { trackVisualViewport } from '../lib/visual-viewport';
  import { labelOf } from '../lib/tree';
  import DocContent from '../parts/DocContent.svelte';
  import Icon, { type IconName } from '../parts/Icon.svelte';
  import Markdown from '../parts/Markdown.svelte';
  import Settings from '../parts/Settings.svelte';
  import { addToEnd } from '../stores/attach';
  import { calendar } from '../stores/calendar.svelte';
  import { library } from '../stores/library.svelte';
  import { prompt } from '../stores/prompt.svelte';
  import { href, parentOf, router, type Route } from '../stores/route.svelte';
  import CalendarDoc from './CalendarDoc.svelte';
  import CalendarView from './CalendarView.svelte';
  import ChatView from './ChatView.svelte';
  import FolderList from './FolderList.svelte';
  import JobBar from './JobBar.svelte';
  import PromptSheet from './PromptSheet.svelte';
  import Sheet from './Sheet.svelte';
  import { sheets } from './sheets.svelte';
  import TableCards from './TableCards.svelte';
  import ThreadSheet from './ThreadSheet.svelte';
  import UploadSheet from './UploadSheet.svelte';

  onMount(() => {
    const stops = [edgeSwipe(), trackVisualViewport()];
    return () => stops.forEach((stop) => stop());
  });

  let menuPath = $state<string | null>(null);
  let menuSheet: Sheet | undefined = $state();
  let afterMenu: ((path: string) => void) | null = null;
  let attachPath = $state<string | null>(null);
  let threadList = $state(false);

  const view = $derived(router.current);
  const node = $derived(view.name === 'doc' || view.name === 'folder' ? library.find(view.path) : null);
  const tab = $derived(view.name === 'calendar' || view.name === 'chat' ? view.name : 'docs');
  const title = $derived.by(() => {
    if (view.name === 'calendar') return '캘린더';
    if (view.name === 'chat') return '대화';
    if (view.name === 'settings') return '설정';
    return node ? labelOf(node) : '문서';
  });
  const up = $derived.by((): Route | null => {
    if (view.name === 'doc' || view.name === 'folder') return parentOf(view.path);
    return view.name === 'settings' ? { name: 'home' } : null;
  });

  // 문서 화면에서 문서 탭을 다시 누르면 목록으로 올라간다
  const docsHref = $derived(href(tab === 'docs' ? { name: 'home' } : router.docs));
  const tabs = $derived<{ id: string; label: string; icon: IconName; href: string }[]>([
    { id: 'docs', label: '문서', icon: 'doc', href: docsHref },
    { id: 'calendar', label: '캘린더', icon: 'calendar', href: href({ name: 'calendar' }) },
    { id: 'chat', label: '대화', icon: 'chat', href: href({ name: 'chat' }) },
  ]);

  function ask(): void {
    if (view.name === 'doc' && node) prompt.scopePath = view.path;
    prompt.open = true;
  }

  // 시트는 히스토리 한 칸을 쓰므로 메뉴가 완전히 닫힌 뒤에 다음 시트를 연다
  function pick(then: (path: string) => void): void {
    afterMenu = then;
    menuSheet?.close();
  }

  function menuClosed(): void {
    const path = menuPath;
    menuPath = null;
    if (path !== null) afterMenu?.(path);
    afterMenu = null;
  }
</script>

<div class="shell" inert={sheets.count > 0}>
  <header>
    {#if up}
      <a class="tool" href={href(up)} aria-label="뒤로"><Icon name="back" size={22} /></a>
    {:else}
      <span class="tool"></span>
    {/if}
    <h1>{title}</h1>
    {#if view.name === 'doc' && node}
      <button class="tool" aria-label="문서 메뉴" onclick={() => (menuPath = view.path)}><Icon name="more" size={22} /></button>
    {:else if view.name === 'home'}
      <a class="tool" href={href({ name: 'settings' })} aria-label="설정"><Icon name="settings" size={22} /></a>
    {:else}
      <span class="tool"></span>
    {/if}
  </header>

  <main>
    {#if view.name === 'settings'}
      <div class="pad"><Settings /></div>
    {:else if view.name === 'calendar'}
      <div class="pad">
        <CalendarView cal={calendar.cal} entries={calendar.entries} linked error={calendar.state === 'error' ? calendar.error : ''} onretry={() => void calendar.load(true)} />
      </div>
    {:else if view.name === 'chat'}
      <ChatView onlist={() => (threadList = true)} />
    {:else if view.name === 'doc'}
      <div class="pad">
        <DocContent>
          {#snippet md(doc)}<Markdown {doc} />{/snippet}
          {#snippet table(doc)}<TableCards {doc} />{/snippet}
          {#snippet cal(doc)}<CalendarDoc {doc} />{/snippet}
        </DocContent>
      </div>
    {:else}
      <FolderList
        nodes={view.name === 'home' ? library.tree.nodes : node?.type === 'folder' ? node.children : null}
        root={view.name === 'home'}
        onmenu={(p) => (menuPath = p)}
      />
    {/if}
  </main>

  {#if view.name !== 'settings'}
    {#if view.name !== 'chat'}<JobBar />{/if}
    <div class="ask">
      <button onclick={ask}><span class:draft={prompt.draft !== ''}>{prompt.draft || '무엇을 할까요?'}</span></button>
    </div>
  {/if}
  <nav aria-label="화면">
    {#each tabs as t (t.id)}
      <a href={t.href} class:on={tab === t.id} aria-current={tab === t.id ? 'page' : undefined}>
        <Icon name={t.icon} size={22} />{t.label}
      </a>
    {/each}
  </nav>
</div>

{#if menuPath !== null}
  {@const doc = library.find(menuPath)}
  <Sheet bind:this={menuSheet} title={doc ? labelOf(doc) : '문서'} onclosed={menuClosed}>
    <button class="menu-item" onclick={() => pick((path) => prompt.openFor(path))}><Icon name="edit" />이 문서에 요청하기</button>
    {#if doc?.type === 'doc' && doc.kind === 'md'}
      <button class="menu-item" onclick={() => pick((path) => (attachPath = path))}><Icon name="file" />파일 붙이기</button>
    {/if}
  </Sheet>
{/if}
{#if attachPath !== null}
  {@const path = attachPath}
  <UploadSheet title="파일 붙이기" onuploaded={(list) => void addToEnd(path, list)} onclosed={() => (attachPath = null)} />
{/if}
{#if threadList}<ThreadSheet onclosed={() => (threadList = false)} />{/if}
{#if prompt.open}<PromptSheet />{/if}

<style>
  .shell { position: fixed; inset: 0; display: flex; flex-direction: column; }
  header {
    display: flex;
    align-items: center;
    padding: env(safe-area-inset-top) max(4px, env(safe-area-inset-right)) 0 max(4px, env(safe-area-inset-left));
    min-height: calc(52px + env(safe-area-inset-top));
    flex-shrink: 0;
  }
  h1 { flex: 1; min-width: 0; text-align: center; font-size: 1.07rem; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tool { width: 48px; height: 48px; display: grid; place-items: center; flex-shrink: 0; }
  main {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 0 env(safe-area-inset-right) 0 env(safe-area-inset-left);
  }
  .pad { padding: 8px 20px 32px; }
  .ask { padding: 8px max(16px, env(safe-area-inset-right)) 8px max(16px, env(safe-area-inset-left)); flex-shrink: 0; }
  .ask button {
    width: 100%;
    min-height: 48px;
    padding: 0 18px;
    border-radius: 24px;
    border: 1px solid var(--border);
    background: var(--side);
    color: var(--text-sub);
    text-align: left;
    font-size: 16px;
  }
  .ask span { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ask .draft { color: var(--text); }
  nav {
    display: flex;
    border-top: 1px solid var(--border);
    padding: 0 env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    flex-shrink: 0;
  }
  nav a {
    flex: 1;
    min-height: 54px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    font-size: 0.75rem;
    color: var(--text-sub);
  }
  nav a.on { color: var(--text); font-weight: 700; }
  .menu-item { width: 100%; min-height: 52px; display: flex; align-items: center; gap: 12px; padding: 0 4px; }
</style>
