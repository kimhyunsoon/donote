<script lang="ts">
  import { onMount } from 'svelte';
  import { edgeSwipe } from '../lib/edge-swipe';
  import { trackVisualViewport } from '../lib/visual-viewport';
  import PageView from '../parts/PageView.svelte';
  import { crumbsOf, siblingsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import HomeViewPick from '../shell/home/HomeViewPick.svelte';
  import RequestCards from '../shell/RequestCards.svelte';
  import AskPanel from '../shell/AskPanel.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import PageMenu from '../shell/PageMenu.svelte';
  import { claude } from '../stores/claude.svelte';
  import { newPage } from '../stores/new-page';
  import { pages } from '../stores/pages.svelte';
  import { notices, type Notice } from '../stores/notices.svelte';
  import { href, router } from '../stores/route.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import Float from './Float.svelte';
  import { sheets } from './sheets.svelte';
  import TreeSheet from './TreeSheet.svelte';

  onMount(() => {
    const stops = [edgeSwipe(), trackVisualViewport()];
    return () => stops.forEach((stop) => stop());
  });

  type Panel = 'search' | 'notices' | 'ai';

  let tree = $state(false);
  let panel = $state<Panel | null>(null);

  /** 열린 창을 닫는다. 창이 바뀌면 새 창의 것이 된다 */
  let shut: () => void = () => {};

  const view = $derived(router.current);
  const LABELS = { search: '찾기', notices: '알림', ai: 'AI' };

  // 창이 히스토리 한 칸을 쓰므로 다른 것은 창이 닫힌 뒤에 한다
  let picked: Notice | null = null;
  let after: DockId | null = null;

  function pick(id: DockId): void {
    if (panel !== null) {
      if (id !== panel) after = id;
      shut();
    } else if (id === 'new') void newPage();
    else if (id === 'tree') tree = true;
    else {
      panel = id;
      if (id === 'notices') notices.show();
      if (id === 'ai') claude.explain();
    }
  }

  function pickNotice(n: Notice): void {
    picked = n;
    shut();
  }

  function closed(): void {
    panel = null;
    const n = picked;
    picked = null;
    if (n) void notices.open(n.id);
    const next = after;
    after = null;
    if (next !== null) pick(next);
  }
</script>

<div class="shell" inert={sheets.count > 0}>
  <header>
    {#if view.name === 'page'}
      <Breadcrumb items={crumbsOf(view)} siblings={siblingsOf(view)} home={href({ name: 'home' })} fold />
      {#if pages.page !== null && pages.editor !== null}<PageMenu id={view.id} wide={false} float />{/if}
    {:else}
      <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={24} /></a>
      <span class="grow"></span>
      <span class="pick"><HomeViewPick /></span>
    {/if}
  </header>

  <main data-scroll>
    {#if view.name === 'page'}
      <PageView />
    {:else}
      <Home />
    {/if}
  </main>

  <div class="bottom" data-bottom>
    <RequestCards onfollow={() => panel !== 'ai' && pick('ai')} />
    <div class="dock"><Dock items={['tree', 'new', 'search', 'ai', 'notices']} active={panel ?? (tree ? 'tree' : null)} unread={notices.unread} alert={claude.blocked} onpick={pick} /></div>
  </div>
</div>

{#if tree}
  <TreeSheet onclosed={() => (tree = false)} />
{/if}
{#if panel}
  {#key panel}
  <Float onopen={(close) => (shut = close)} label={LABELS[panel]} narrow={panel === 'notices'} onclosed={closed}>
    {#if panel === 'search'}
      <SearchPanel onpick={() => {}} />
    {:else if panel === 'notices'}
      <NoticeList notices={notices.list} onopen={pickNotice} onreadall={() => void notices.read()} />
    {:else}
      <AskPanel onclose={() => shut()} />
    {/if}
  </Float>
  {/key}
{/if}

<style>
  /* 화면 자판이 올라오면 화면을 밀어 올리지 않고 보이는 영역에 맞춰 줄어든다 */
  .shell { position: fixed; left: 0; right: 0; top: var(--vv-top, 0px); height: var(--vv-height, 100%); display: flex; flex-direction: column; }
  header, main, .bottom { width: 100%; max-width: 720px; margin: 0 auto; }
  /* 헤더는 바탕 없이 본문 위에 떠 있고, 경로와 버튼만 띠와 원으로 보인다 */
  header {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    z-index: 30;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: calc(10px + env(safe-area-inset-top)) max(12px, env(safe-area-inset-right)) 0 max(12px, env(safe-area-inset-left));
    pointer-events: none;
  }
  header > :global(*) { pointer-events: auto; }
  /* 설치 앱은 상태바 밑을 흐리게 그린다. 그 흐림에 걸리지 않게 헤더와 본문의 시작을 조금 더 내린다 */
  @media (display-mode: standalone) {
    header { padding-top: calc(18px + env(safe-area-inset-top)); }
    main { padding-top: calc(74px + env(safe-area-inset-top)); scroll-padding-top: calc(70px + env(safe-area-inset-top)); }
  }
  .brand, .pick > :global(.seg) { border: 1px solid var(--line); background: color-mix(in srgb, var(--raise) 84%, transparent); -webkit-backdrop-filter: blur(14px); backdrop-filter: blur(14px); box-shadow: var(--shadow); }
  .brand { display: flex; align-items: center; min-height: 44px; padding: 0 16px 0 12px; border-radius: 22px; }
  .pick > :global(.seg) { border-radius: 22px; padding: 4px; }
  .pick > :global(.seg button) { border-radius: 18px; }
  main {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    /* 떠 있는 헤더와 아래 막대에 처음과 끝이 가리지 않게 한다 */
    padding: calc(66px + env(safe-area-inset-top)) max(var(--gutter), env(safe-area-inset-right)) calc(110px + env(safe-area-inset-bottom)) max(var(--gutter), env(safe-area-inset-left));
    scroll-padding-top: calc(62px + env(safe-area-inset-top));
    scroll-padding-bottom: calc(110px + env(safe-area-inset-bottom));
  }
  /* 굴리는 칸이 그림자를 자르지 않게 한다 */
  .bottom > :global(.cards:not(:empty)) { margin: -28px -16px -32px; padding: 28px 16px 46px; max-height: 60dvh; overflow-y: auto; }
  .bottom { position: absolute; left: 0; right: 0; bottom: 0; z-index: 40; padding: 8px max(16px, env(safe-area-inset-right)) max(14px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left)); pointer-events: none; }
  .bottom > :global(*) { pointer-events: auto; }
  .dock { display: flex; justify-content: center; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
</style>
