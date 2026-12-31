<script lang="ts">
  import { onMount } from 'svelte';
  import { keyboardUp, trackVisualViewport, typing } from '../lib/visual-viewport';
  import PageView from '../parts/PageView.svelte';
  import { copyPath, crumbsOf, siblingsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import DownloadCards from '../shell/DownloadCards.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import PageMenu from '../shell/PageMenu.svelte';
  import { pages } from '../stores/pages.svelte';
  import { prefs } from '../stores/prefs.svelte';
  import { session } from '../stores/session.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import { push } from '../stores/push.svelte';
  import { notices, type Notice } from '../stores/notices.svelte';
  import { href, router } from '../stores/route.svelte';
  import { fade } from '../lib/motion';
  import Avatar from '../ui/Avatar.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Icon from '../ui/Icon.svelte';
  import Logo from '../ui/Logo.svelte';
  import Menu from '../ui/Menu.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import Popover from '../ui/Popover.svelte';
  import MemoryView from '../shell/pensieve/MemoryView.svelte';
  import PensieveList from '../shell/pensieve/PensieveList.svelte';
  import ProposalView from '../shell/pensieve/ProposalView.svelte';
  import SettingsSheet from './SettingsSheet.svelte';
  import Sheet from './Sheet.svelte';
  import { sheets } from './sheets.svelte';
  import TreeSheet from './TreeSheet.svelte';

  /** 본문에서 글을 쓰는 중이라 아래 막대를 숨긴다 */
  let writing = $state(false);
  /** 아래 막대를 숨긴 동안. 글을 쓰기 시작하면 바로 숨고, 다 쓴 뒤에는 자판이 내려간 다음에 나타난다 */
  let away = $state(false);
  let showing: ReturnType<typeof setTimeout> | undefined;
  /** 자판이 다 내려가고 나서 막대가 나타나기까지(ms). 내려가는 자판 위에 막대가 잠깐 보이지 않게 한다 */
  const SETTLE = 200;
  const touch = matchMedia('(pointer: coarse)');

  // 초점이 다른 칸으로 옮겨 가는 사이에 막대가 깜빡이지 않게 옮겨 간 뒤에 본다
  function look(): void {
    requestAnimationFrame(() => {
      const el = document.activeElement;
      writing = typing(el) && !!el.closest('main') && (touch.matches || keyboardUp());
      clearTimeout(showing);
      if (writing) away = true;
      // 자판이 내려가면 보이는 영역이 다시 커지며 여기로 다시 온다
      else if (away && !keyboardUp()) showing = setTimeout(() => (away = false), SETTLE);
    });
  }

  onMount(() => {
    const stops = [trackVisualViewport()];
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

  type Panel = 'search' | 'notices';

  /** 프로필 단추의 메뉴 */
  let menu = $state(false);
  let meButton: HTMLButtonElement | undefined = $state();
  const MENU = [
    { id: 'settings', label: '설정', icon: 'gear' as const },
    { id: 'pensieve', label: '내 Pensieve', icon: 'brain' as const },
  ];

  function pickMenu(id: string): void {
    menu = false;
    if (id === 'settings') pick('settings');
    else router.open(href({ name: 'pensieve' }));
  }

  let tree = $state(false);
  let settings = $state(false);
  /** 설정을 연결 쪽부터 연다 */
  let linkFirst = $state(false);
  let panel = $state<Panel | null>(null);

  let sheet: Sheet | undefined = $state();
  /** 시트가 닫히기 시작했다. 아래 막대의 강조는 다 닫히기를 기다리지 않고 끈다 */
  let leaving = $state(false);

  /** 열린 창을 닫는다 */
  function shut(): void {
    sheet?.close();
  }

  const view = $derived(router.current);
  /** 넓게 보기로 둔 페이지. 본문 폭보다 넓은 화면에서만 넓어진다 */
  const wide = $derived(view.name === 'page' && viewport.roomy && prefs.wide.has(view.id));
  const LABELS = { search: '찾기', notices: '알림' };

  // 다른 것은 창이 다 내려간 뒤에 한다
  let picked: Notice | null = null;
  let after: DockId | null = null;

  function pick(id: DockId): void {
    if (panel !== null) {
      if (id !== panel) after = id;
      shut();
    } else if (id === 'tree') {
      leaving = false;
      tree = true;
    } else if (id === 'settings') {
      leaving = false;
      settings = true;
    } else if (id !== 'new') {
      leaving = false;
      panel = id;
      if (id === 'notices') notices.show();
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

{#snippet me()}
  <button type="button" class="me" aria-label="프로필 메뉴" aria-haspopup="menu" aria-expanded={menu} title={session.name} bind:this={meButton} onclick={() => (menu = !menu)}><Avatar emoji={session.emoji} size={34} /></button>
{/snippet}

<div class="shell" inert={sheets.count > 0}>
  <header>
    {#if view.name === 'page'}
      <Breadcrumb items={crumbsOf(view)} siblings={siblingsOf(view)} home={href({ name: 'home' })} fold copy={view.name === 'page' ? () => void copyPath(view.id) : undefined} />
      {@render me()}
      {#if pages.page !== null && pages.editor !== null}<PageMenu id={view.id} wide={viewport.roomy} float />{/if}
    {:else}
      <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo size={24} /></a>
      <span class="grow"></span>
      {@render me()}
    {/if}
  </header>

  <main data-scroll>
    <div class="col" class:wide>
      {#if view.name === 'page'}
        <PageView />
      {:else if view.name === 'pensieve' || view.name === 'graph' || view.name === 'proposals' || view.name === 'admin'}
        <PensieveList view={view.name} part={view.name === 'admin' ? view.part : undefined} onsettings={() => ((linkFirst = true), pick('settings'))} />
      {:else if view.name === 'proposal'}
        {#key view.id}<ProposalView id={view.id} />{/key}
      {:else if view.name === 'memory'}
        {#key view.id}<MemoryView id={view.id} />{/key}
      {:else}
        <Home />
      {/if}
    </div>
  </main>

  <div class="bottom" class:away data-bottom inert={away}>
    <DownloadCards />
    <div class="dock"><Dock items={['tree', 'search', 'notices', 'settings']} active={leaving ? null : (panel ?? (tree ? 'tree' : settings ? 'settings' : null))} unread={notices.unread} muted={push.muted} onpick={pick} /></div>
  </div>
  {#if writing}
    <!-- 글을 쓰는 동안 숨긴 아래 막대 대신 자판을 내리는 단추를 둔다. 눌러도 쓰던 칸의 초점을 먼저 빼앗지 않는다 -->
    <button type="button" class="done" aria-label="자판 내리기" title="자판 내리기" onmousedown={(e) => e.preventDefault()} onclick={() => (document.activeElement as HTMLElement | null)?.blur()} transition:fade>
      <Icon name="keyboard" size={22} />
    </button>
  {/if}
</div>

{#if menu && meButton}
  <Popover label="프로필 메뉴" anchor={meButton} width={200} align="end" onclose={() => (menu = false)}>
    <Menu label="프로필 메뉴" focus items={MENU} onpick={pickMenu} onclose={() => (menu = false)} />
  </Popover>
{/if}
{#if tree}
  <TreeSheet onclosing={() => (leaving = true)} onclosed={() => (tree = false)} />
{/if}
{#if settings}
  <SettingsSheet start={linkFirst ? 'link' : 'general'} onclosing={() => (leaving = true)} onclosed={() => ((settings = false), (linkFirst = false))} />
{/if}
{#if panel}
  {#key panel}
  <Sheet bind:this={sheet} title={LABELS[panel]} snug={panel === 'search'} onclosing={() => (leaving = true)} onclosed={closed}>
    {#if panel === 'search'}
      <SearchPanel focus={false} onpick={() => {}} />
    {:else}
      <NoticeList notices={notices.list} unreadOnly={prefs.unreadOnly} onunreadonly={(on) => prefs.setUnreadOnly(on)} muted={push.muted} onunmute={() => void push.unmute()} onopen={pickNotice} onreadall={() => void notices.read()} />
    {/if}
  </Sheet>
  {/key}
{/if}

<style>
  /* 화면 자판이 올라오면 화면을 밀어 올리지 않고 보이는 영역에 맞춰 줄어든다 */
  .shell { position: fixed; left: 0; right: 0; top: var(--vv-top, 0px); height: var(--vv-height, 100%); display: flex; flex-direction: column; }
  /* 헤더와 스크롤 칸은 화면 끝까지 두고 본문과 아래 막대만 가운데 720 안에 둔다 */
  .bottom { width: 100%; max-width: 720px; margin: 0 auto; }
  .col { max-width: calc(720px - 2 * var(--gutter)); margin: 0 auto; }
  .col.wide { max-width: none; }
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
  .brand, .me { border: 1px solid var(--line); background: color-mix(in srgb, var(--raise) 84%, transparent); -webkit-backdrop-filter: blur(14px); backdrop-filter: blur(14px); box-shadow: var(--shadow); }
  .brand { display: flex; align-items: center; min-height: 44px; padding: 0 16px 0 12px; border-radius: 22px; }
  .me { display: grid; place-items: center; flex-shrink: 0; width: 44px; height: 44px; border-radius: 50%; }
  .me:active { transform: scale(var(--press)); }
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
    --fill: calc(100dvh - 196px - env(safe-area-inset-top) - env(safe-area-inset-bottom));
  }
  /* 굴리는 칸이 그림자를 자르지 않게 한다 */
  .bottom > :global(.cards:not(:empty)) { margin: -28px -16px -32px; padding: 28px 16px 46px; max-height: 60dvh; overflow-y: auto; }
  .bottom { position: absolute; left: 0; right: 0; bottom: 0; z-index: 40; padding: 8px max(16px, env(safe-area-inset-right)) max(14px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left)); pointer-events: none; transition: opacity var(--t-pop) var(--ease-pop), transform var(--t-pop) var(--ease-pop); }
  /* 화면 자판 위에서는 아래 안전 영역이 없다 */
  :global(html.kb) .bottom { padding-bottom: 8px; }
  /* iOS 는 자판이 오르면 쓰는 줄을 자판 위 영역의 가운데로 옮긴다. 마지막 줄도 미리 그 자리까지 스크롤할 수 있게 끝에 빈 곳을 둔다 */
  :global(html.held) main { padding-bottom: 75lvh; }
  :global(html.kb) .done { bottom: 8px; }
  .done { position: absolute; right: max(16px, env(safe-area-inset-right)); bottom: max(14px, env(safe-area-inset-bottom)); z-index: 41; display: grid; place-items: center; width: 44px; height: 44px; border: 1px solid var(--line); border-radius: 50%; background: var(--raise); box-shadow: var(--shadow); color: var(--ink); }
  .done:active { transform: scale(var(--press)); }
  /* 본문에서 글을 쓰는 동안은 옅게 내려 숨긴다 */
  /* 숨을 때는 떠 있는 창이 닫히듯 짧게, 나타날 때는 열리듯 아래에서 올라온다 */
  .bottom.away { opacity: 0; transform: translateY(16px); transition-duration: var(--t-pop-out); transition-timing-function: var(--ease-pop-out); }
  /* 숨는 동안 자판이 올라 틀이 줄어도 막대는 화면 바닥에서 내려가며 옅어진다 */
  .bottom.away { position: fixed; }
  .bottom.away > :global(*) { pointer-events: none; }
  .bottom > :global(*) { pointer-events: auto; }
  .dock { display: flex; justify-content: center; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
</style>
