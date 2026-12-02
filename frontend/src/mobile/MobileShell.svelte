<script lang="ts">
  import { onMount } from 'svelte';
  import { edgeSwipe } from '../lib/edge-swipe';
  import { unfold } from '../lib/motion';
  import { trackVisualViewport } from '../lib/visual-viewport';
  import PageView from '../parts/PageView.svelte';
  import AskBox from '../shell/AskBox.svelte';
  import { crumbsOf, siblingsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import HomeViewPick from '../shell/home/HomeViewPick.svelte';
  import RequestCards from '../shell/RequestCards.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import { ask } from '../stores/ask.svelte';
  import { newPage } from '../stores/new-page';
  import { notices, type Notice } from '../stores/notices.svelte';
  import { href, router } from '../stores/route.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Button from '../ui/Button.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import PromptBar from '../ui/PromptBar.svelte';
  import Sheet from './Sheet.svelte';
  import { sheets } from './sheets.svelte';
  import TreeSheet from './TreeSheet.svelte';

  onMount(() => {
    const stops = [edgeSwipe(), trackVisualViewport()];
    return () => stops.forEach((stop) => stop());
  });

  type Open = 'tree' | 'search' | 'notices' | 'ai';

  let sheet = $state<Open | null>(null);
  let open: Sheet | undefined = $state();

  const view = $derived(router.current);
  const TITLES = { search: '찾기', notices: '알림', ai: 'AI' };

  // 시트가 히스토리 한 칸을 쓰므로 닫힌 뒤에 옮겨 간다
  let picked: Notice | null = null;

  function pick(id: DockId): void {
    if (id === 'new') void newPage();
    else {
      sheet = id;
      if (id === 'notices') notices.show();
    }
  }

  function pickNotice(n: Notice): void {
    picked = n;
    open?.close();
  }

  function closed(): void {
    sheet = null;
    const n = picked;
    picked = null;
    if (n) void notices.open(n.id);
  }

  function send(): void {
    void ask.send();
    open?.close();
  }
</script>

<div class="shell" inert={sheets.count > 0}>
  <header>
    {#if view.name === 'page'}
      <Breadcrumb items={crumbsOf(view, true)} siblings={siblingsOf(view)} />
    {:else}
      <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={28} /></a>
      <span class="grow"></span>
      <HomeViewPick />
    {/if}
  </header>

  <main>
    {#if view.name === 'page'}
      <PageView />
    {:else}
      <Home />
    {/if}
  </main>

  <div class="bottom" data-bottom>
    <RequestCards onfollow={() => (sheet = 'ai')} />
    <div class="dock"><Dock items={['tree', 'new', 'search', 'ai', 'notices']} active={sheet} unread={notices.unread} onpick={pick} /></div>
  </div>
</div>

{#if sheet === 'tree'}
  <TreeSheet onclosed={() => (sheet = null)} />
{:else if sheet}
  <Sheet bind:this={open} title={TITLES[sheet]} onclosed={closed}>
    {#if sheet === 'search'}
      <SearchPanel onpick={() => {}} />
    {:else if sheet === 'notices'}
      <NoticeList titled={false} notices={notices.list} onopen={pickNotice} onreadall={() => void notices.read()} />
    {:else}
      <div class="ask">
        {#if ask.follow}
          <div class="follow" transition:unfold>
            <span class="grow"><span class="sub">이어서</span> {ask.follow.prompt}</span>
            <Button small variant="ghost" icon="x" aria-label="새 요청으로" onclick={() => (ask.follow = null)} />
          </div>
        {/if}
        <PromptBar ready={ask.ready} onsend={send}>
          <AskBox focus placeholder={view.name === 'page' ? '이 페이지에서 바꿀 것' : '무엇을 바꿀까요'} onsend={send} />
        </PromptBar>
      </div>
    {/if}
  </Sheet>
{/if}

<style>
  .shell { position: fixed; inset: 0; display: flex; flex-direction: column; }
  header, main, .bottom { width: 100%; max-width: 720px; margin: 0 auto; }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: calc(64px + env(safe-area-inset-top));
    padding: calc(10px + env(safe-area-inset-top)) max(var(--gutter), env(safe-area-inset-right)) 4px max(var(--gutter), env(safe-area-inset-left));
    flex-shrink: 0;
  }
  .brand { display: flex; align-items: center; min-height: 44px; }
  main {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 6px max(var(--gutter), env(safe-area-inset-right)) 32px max(var(--gutter), env(safe-area-inset-left));
  }
  /* 굴리는 칸이 그림자를 자르지 않게 한다 */
  .bottom > :global(.cards:not(:empty)) { margin: -28px -16px -32px; padding: 28px 16px 46px; max-height: 60dvh; overflow-y: auto; }
  .bottom { flex-shrink: 0; padding: 8px max(16px, env(safe-area-inset-right)) max(14px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left)); }
  .dock { display: flex; justify-content: center; }
  .ask { padding: 4px 0 8px; }
  .follow { display: flex; align-items: center; gap: 8px; padding: 0 8px 4px 20px; font-size: var(--fs-small); }
  .follow .grow { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
