<script lang="ts">
  import { onMount } from 'svelte';
  import { edgeSwipe } from '../lib/edge-swipe';
  import { unfold } from '../lib/motion';
  import { trackVisualViewport } from '../lib/visual-viewport';
  import PageView from '../parts/PageView.svelte';
  import AskBox from '../shell/AskBox.svelte';
  import { crumbsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import RequestCards from '../shell/RequestCards.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import Settings from '../shell/Settings.svelte';
  import { ask } from '../stores/ask.svelte';
  import { notices, type Notice } from '../stores/notices.svelte';
  import { href, router } from '../stores/route.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Button from '../ui/Button.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import PromptBar from '../ui/PromptBar.svelte';
  import Sheet from './Sheet.svelte';
  import { sheets } from './sheets.svelte';

  onMount(() => {
    const stops = [edgeSwipe(), trackVisualViewport()];
    return () => stops.forEach((stop) => stop());
  });

  let sheet = $state<'search' | 'notices' | null>(null);
  let open: Sheet | undefined = $state();

  const view = $derived(router.current);

  // 시트가 히스토리 한 칸을 쓰므로 닫힌 뒤에 옮겨 간다
  let picked: Notice | null = null;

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
</script>

<div class="shell" inert={sheets.count > 0}>
  <header>
    {#if view.name === 'home'}
      <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={28} /></a>
      <span class="grow"></span>
      <Button variant="ghost" onclick={() => (sheet = 'search')}>찾기</Button>
      <Button variant="ghost" onclick={() => ((sheet = 'notices'), notices.show())}>{notices.unread > 0 ? `알림 ${notices.unread}` : '알림'}</Button>
      <Button variant="ghost" onclick={() => router.go({ name: 'settings' })}>설정</Button>
    {:else}
      <Breadcrumb items={crumbsOf(view)} />
    {/if}
  </header>

  <main>
    {#if view.name === 'settings'}
      <Settings />
    {:else if view.name === 'page'}
      <PageView />
    {:else}
      <Home />
    {/if}
  </main>

  {#if view.name !== 'settings'}
    <div class="ask" data-bottom>
      <RequestCards onfollow={() => {}} />
      {#if ask.follow}
        <div class="follow" transition:unfold>
          <span class="grow"><span class="sub">이어서</span> {ask.follow.prompt}</span>
          <Button small variant="ghost" icon="x" aria-label="새 요청으로" onclick={() => (ask.follow = null)} />
        </div>
      {/if}
      <PromptBar ready={ask.ready} onsend={() => void ask.send()}>
        <AskBox placeholder={view.name === 'page' ? '이 페이지에서 바꿀 것' : '무엇을 바꿀까요'} onsend={() => void ask.send()} />
      </PromptBar>
    </div>
  {/if}
</div>

{#if sheet}
  <Sheet bind:this={open} title={sheet === 'search' ? '찾기' : '알림'} onclosed={closed}>
    {#if sheet === 'search'}
      <SearchPanel onpick={() => {}} />
    {:else}
      <NoticeList titled={false} notices={notices.list} onopen={pickNotice} onreadall={() => void notices.read()} />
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
  /* 굴리는 칸이 그림자를 자르지 않게 한다 */
  .ask > :global(.cards:not(:empty)) { margin: -28px -16px -32px; padding: 28px 16px 46px; max-height: 60dvh; overflow-y: auto; }
  .follow { display: flex; align-items: center; gap: 8px; padding: 0 8px 4px 20px; font-size: var(--fs-small); }
  .follow .grow { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ask { flex-shrink: 0; padding: 8px max(16px, env(safe-area-inset-right)) max(22px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left)); }
</style>
