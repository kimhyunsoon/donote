<script lang="ts">
  import { onMount } from 'svelte';
  import { edgeSwipe } from '../lib/edge-swipe';
  import { keyboardUp, trackVisualViewport, typing } from '../lib/visual-viewport';
  import PageView from '../parts/PageView.svelte';
  import { crumbsOf, siblingsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import HomeViewPick from '../shell/home/HomeViewPick.svelte';
  import RequestCards from '../shell/RequestCards.svelte';
  import AskPanel, { warm } from '../shell/AskPanel.svelte';
  import { ask } from '../stores/ask.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import PageMenu from '../shell/PageMenu.svelte';
  import { claude } from '../stores/claude.svelte';
  import { pages } from '../stores/pages.svelte';
  import { notices, type Notice } from '../stores/notices.svelte';
  import { href, router } from '../stores/route.svelte';
  import { duration, fade } from '../lib/motion';
  import { cubicOut } from 'svelte/easing';
  import type { TransitionConfig } from 'svelte/transition';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Icon from '../ui/Icon.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import Float from './Float.svelte';
  import { sheets } from './sheets.svelte';
  import TreeSheet from './TreeSheet.svelte';

  /** 본문에서 글을 쓰는 중이라 아래 막대를 숨긴다 */
  let writing = $state(false);
  const touch = matchMedia('(pointer: coarse)');

  // 초점이 다른 칸으로 옮겨 가는 사이에 막대가 깜빡이지 않게 옮겨 간 뒤에 본다
  function look(): void {
    requestAnimationFrame(() => {
      const el = document.activeElement;
      writing = typing(el) && !!el.closest('main') && (touch.matches || keyboardUp());
    });
  }

  // AI 창이 지난 요청을 가진 채 열리게, 페이지를 열고 잠시 뒤 받아 둔다
  $effect(() => {
    const id = ask.page?.id ?? null;
    const timer = setTimeout(() => void warm(id), 1500);
    return () => clearTimeout(timer);
  });

  onMount(() => {
    const stops = [edgeSwipe(), trackVisualViewport()];
    const vv = window.visualViewport;
    vv?.addEventListener('resize', look);
    document.addEventListener('focusin', look);
    document.addEventListener('focusout', look);
    return () => {
      stops.forEach((stop) => stop());
      vv?.removeEventListener('resize', look);
      document.removeEventListener('focusin', look);
      document.removeEventListener('focusout', look);
    };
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
    } else if (id === 'tree') tree = true;
    else if (id !== 'new') {
      panel = id;
      if (id === 'notices') notices.show();
    }
  }

  function pickNotice(n: Notice): void {
    picked = n;
    shut();
  }

  // 창과 같은 길이로 짙어지고, 창이 줄어드는 동안 고르게 옅어진다
  function dim(_: Element): TransitionConfig {
    return { duration: duration('--t-pop'), easing: cubicOut, css: (t) => `opacity:${t}` };
  }

  function undim(_: Element): TransitionConfig {
    return { duration: duration('--t-pop-out'), css: (t) => `opacity:${t}` };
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

  {#if panel}
    <!-- 검색, AI, 알림 창이 떠 있으면 시트처럼 뒤를 어둡게 한다. 아래 막대는 그 위에 밝게 남는다 -->
    <div class="shade" in:dim out:undim></div>
  {/if}
  <div class="bottom" class:away={writing} data-bottom inert={writing}>
    <RequestCards onfollow={() => panel !== 'ai' && pick('ai')} />
    <div class="dock"><Dock items={['tree', 'search', 'ai', 'notices']} active={panel ?? (tree ? 'tree' : null)} unread={notices.unread} alert={claude.blocked} onpick={pick} /></div>
  </div>
  {#if writing}
    <!-- 글을 쓰는 동안 숨긴 아래 막대 대신 자판을 내리는 단추를 둔다. 눌러도 쓰던 칸의 초점을 먼저 빼앗지 않는다 -->
    <button type="button" class="done" aria-label="자판 내리기" title="자판 내리기" onmousedown={(e) => e.preventDefault()} onclick={() => (document.activeElement as HTMLElement | null)?.blur()} transition:fade>
      <Icon name="keyboard" size={22} />
    </button>
  {/if}
</div>

{#if tree}
  <TreeSheet onclosed={() => (tree = false)} />
{/if}
{#if panel}
  {#key panel}
  <Float onopen={(close) => (shut = close)} label={LABELS[panel]} narrow={panel === 'notices'} fill={panel === 'ai'} onclosed={closed}>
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
    main { padding-top: calc(94px + env(safe-area-inset-top)); scroll-padding-top: calc(78px + env(safe-area-inset-top)); }
  }
  .brand, .pick > :global(.seg) { border: 1px solid var(--line); background: color-mix(in srgb, var(--raise) 84%, transparent); -webkit-backdrop-filter: blur(14px); backdrop-filter: blur(14px); box-shadow: var(--shadow); }
  .brand { display: flex; align-items: center; min-height: 44px; padding: 0 16px 0 12px; border-radius: 22px; }
  .pick > :global(.seg) { border-radius: 22px; padding: 4px; }
  .pick > :global(.seg button) { border-radius: 18px; }
  main {
    flex: 1;
    min-height: 0;
    position: relative;
    overflow-y: auto;
    overscroll-behavior: contain;
    /* 떠 있는 헤더와 아래 막대에 처음과 끝이 가리지 않게 한다 */
    padding: calc(86px + env(safe-area-inset-top)) max(var(--gutter), env(safe-area-inset-right)) calc(110px + env(safe-area-inset-bottom)) max(var(--gutter), env(safe-area-inset-left));
    scroll-padding-top: calc(70px + env(safe-area-inset-top));
    scroll-padding-bottom: calc(110px + env(safe-area-inset-bottom));
  }
  /* 굴리는 칸이 그림자를 자르지 않게 한다 */
  .bottom > :global(.cards:not(:empty)) { margin: -28px -16px -32px; padding: 28px 16px 46px; max-height: 60dvh; overflow-y: auto; }
  .shade { position: absolute; inset: 0; z-index: 35; background: var(--dim); pointer-events: none; }
  .bottom { position: absolute; left: 0; right: 0; bottom: 0; z-index: 40; padding: 8px max(16px, env(safe-area-inset-right)) max(14px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left)); pointer-events: none; transition: opacity var(--t) var(--ease), transform var(--t) var(--ease); }
  /* 화면 자판 위에서는 아래 안전 영역이 없다 */
  :global(html.kb) .bottom { padding-bottom: 8px; }
  :global(html.kb) .done { bottom: 8px; }
  .done { position: absolute; right: max(16px, env(safe-area-inset-right)); bottom: max(14px, env(safe-area-inset-bottom)); z-index: 41; display: grid; place-items: center; width: 44px; height: 44px; border: 1px solid var(--line); border-radius: 50%; background: var(--raise); box-shadow: var(--shadow); color: var(--ink); }
  .done:active { transform: scale(var(--press)); }
  /* 본문에서 글을 쓰는 동안은 옅게 내려 숨긴다 */
  .bottom.away { opacity: 0; transform: translateY(16px); }
  .bottom.away > :global(*) { pointer-events: none; }
  .bottom > :global(*) { pointer-events: auto; }
  .dock { display: flex; justify-content: center; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
</style>
