<script lang="ts">
  import { onMount } from 'svelte';
  import { edgeSwipe } from '../lib/edge-swipe';
  import { trackVisualViewport } from '../lib/visual-viewport';
  import DocContent from '../parts/DocContent.svelte';
  import Markdown from '../parts/Markdown.svelte';
  import { crumbsOf } from '../shell/crumbs';
  import PageList from '../shell/PageList.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import Settings from '../shell/Settings.svelte';
  import { library } from '../stores/library.svelte';
  import { href, router } from '../stores/route.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Button from '../ui/Button.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import PromptBar from '../ui/PromptBar.svelte';
  import CalendarDoc from './CalendarDoc.svelte';
  import Sheet from './Sheet.svelte';
  import { sheets } from './sheets.svelte';
  import TableCards from './TableCards.svelte';

  onMount(() => {
    const stops = [edgeSwipe(), trackVisualViewport()];
    return () => stops.forEach((stop) => stop());
  });

  let sheet = $state<'search' | 'notices' | null>(null);
  let open: Sheet | undefined = $state();

  const view = $derived(router.current);
  const node = $derived(view.name === 'folder' ? library.find(view.path) : null);
</script>

<div class="shell" inert={sheets.count > 0}>
  <header>
    {#if view.name === 'home'}
      <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={28} /></a>
      <span class="grow"></span>
      <Button variant="ghost" onclick={() => (sheet = 'search')}>찾기</Button>
      <Button variant="ghost" onclick={() => (sheet = 'notices')}>알림</Button>
      <Button variant="ghost" onclick={() => router.go({ name: 'settings' })}>설정</Button>
    {:else}
      <Breadcrumb items={crumbsOf(view)} />
    {/if}
  </header>

  <main>
    {#if view.name === 'settings'}
      <Settings />
    {:else if view.name === 'doc'}
      <DocContent>
        {#snippet md(doc)}<Markdown {doc} />{/snippet}
        {#snippet table(doc)}<TableCards {doc} />{/snippet}
        {#snippet cal(doc)}<CalendarDoc {doc} />{/snippet}
      </DocContent>
    {:else if view.name === 'folder'}
      {#if node?.type === 'folder'}<h1 class="disp">{node.name}</h1>{/if}
      <PageList nodes={node?.type === 'folder' ? node.children : null} />
    {:else}
      <PageList nodes={library.tree.nodes} />
    {/if}
  </main>

  {#if view.name !== 'settings'}
    <div class="ask"><PromptBar value="" disabled placeholder={view.name === 'home' ? '무엇을 바꿀까요' : '이 페이지에서 바꿀 것'} onsend={() => {}} /></div>
  {/if}
</div>

{#if sheet}
  <Sheet bind:this={open} title={sheet === 'search' ? '찾기' : '알림'} onclosed={() => (sheet = null)}>
    {#if sheet === 'search'}
      <SearchPanel onpick={() => {}} />
    {:else}
      <NoticeList titled={false} notices={[]} onopen={() => {}} onreadall={() => {}} />
    {/if}
  </Sheet>
{/if}

<style>
  .shell { position: fixed; inset: 0; display: flex; flex-direction: column; }
  header, main, .ask { width: 100%; max-width: 720px; margin: 0 auto; }
  header {
    display: flex;
    align-items: center;
    min-height: calc(64px + env(safe-area-inset-top));
    padding: calc(10px + env(safe-area-inset-top)) max(var(--gutter), env(safe-area-inset-right)) 4px max(var(--gutter), env(safe-area-inset-left));
    flex-shrink: 0;
  }
  header > :global(button) { padding: 0 8px; }
  header > :global(button:last-child) { margin-right: -8px; }
  .brand { display: flex; align-items: center; min-height: 44px; }
  main {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 6px max(var(--gutter), env(safe-area-inset-right)) 32px max(var(--gutter), env(safe-area-inset-left));
  }
  h1 { font-size: var(--fs-title); margin-bottom: 12px; }
  .ask { flex-shrink: 0; padding: 8px max(16px, env(safe-area-inset-right)) max(22px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left)); }
</style>
