<script lang="ts">
  import { untrack } from 'svelte';
  import { leave } from '../lib/motion';
  import PageView from '../parts/PageView.svelte';
  import { copyPath, crumbsOf, siblingsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import HomeViewPick from '../shell/home/HomeViewPick.svelte';
  import PageMenu from '../shell/PageMenu.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import SettingsModal from '../shell/SettingsModal.svelte';
  import { newPage } from '../stores/new-page';
  import { notices } from '../stores/notices.svelte';
  import { pages } from '../stores/pages.svelte';
  import { push } from '../stores/push.svelte';
  import { prefs } from '../stores/prefs.svelte';
  import { inPensieve, router } from '../stores/route.svelte';
  import UploadCard from '../shell/UploadCard.svelte';
  import DownloadCards from '../shell/DownloadCards.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import NoticeList from '../ui/NoticeList.svelte';
  import MemoryView from '../shell/pensieve/MemoryView.svelte';
  import PensieveList from '../shell/pensieve/PensieveList.svelte';
  import ProposalView from '../shell/pensieve/ProposalView.svelte';
  import SidePanel from './SidePanel.svelte';

  let panel = $state<'search' | 'notices' | null>(null);

  let settings = $state(false);
  /** 설정을 연결 쪽부터 연다 */
  let linkFirst = $state(false);
  const LABELS = { search: '찾기', notices: '알림' };

  let panelEl: HTMLElement | undefined = $state();

  const view = $derived(router.current);
  const wide = $derived(view.name === 'page' && prefs.wide.has(view.id));
  const shown = $derived(view.name === 'page' && pages.page !== null && pages.editor !== null);

  function pick(id: DockId): void {
    if (id === 'search' || id === 'notices') {
      panel = panel === id ? null : id;
    } else if (id === 'new') {
      panel = null;
      void newPage();
    } else if (id === 'settings') {
      panel = null;
      settings = true;
    }
  }

  $effect(() => {
    if (panel === 'notices') untrack(() => notices.show());
  });

  // 아래 막대 창은 보던 화면에 딸린다. 뒤로 가기나 앞으로 가기로 다른 화면에 가면 닫는다
  const place = $derived(view.name === 'page' ? view.id : view.name);
  $effect(() => {
    void place;
    untrack(() => (panel = null));
  });

  function closePanel(): void {
    const id = panel;
    panel = null;
    document.querySelector<HTMLElement>(`[data-dock="${id}"]`)?.focus();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      panel = 'search';
    } else if (e.key === 'Escape' && panel && !e.defaultPrevented) {
      e.preventDefault();
      closePanel();
    }
  }

  function outside(e: PointerEvent): void {
    const t = e.target as HTMLElement;
    // 창에서 연 메뉴와 떠 있는 카드를 누른 것은 바깥이 아니다
    if (panel && !panelEl?.contains(t) && !t.closest('[data-dock], .pop, dialog, .cards')) panel = null;
  }

  // 받지 않는 자리에 파일을 놓아도 브라우저가 그 파일로 옮겨 가지 않게 한다
  function block(e: DragEvent): void {
    if (e.defaultPrevented || !e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'none';
  }
</script>

<svelte:window {onkeydown} onpointerdown={outside} ondragover={block} ondrop={block} />

<SidePanel onsettings={() => (settings = true)} />

<div class="shell {view.name}" data-scroll>
  <header class="col {view.name}" class:wide>
    {#if view.name === 'page'}
      <Breadcrumb items={crumbsOf(view)} siblings={siblingsOf(view)} pill copy={view.name === 'page' ? () => void copyPath(view.id) : undefined} />
      <span class="grow"></span>
      {#if shown}<PageMenu id={view.id} float />{/if}
    {:else}
      <span class="grow"></span>
      {#if !inPensieve(view)}<HomeViewPick />{/if}
    {/if}
  </header>

  <main class="col {view.name}" class:wide>
    {#if view.name === 'page'}
      <PageView />
    {:else if view.name === 'pensieve' || view.name === 'graph' || view.name === 'proposals' || view.name === 'admin'}
      <PensieveList view={view.name} part={view.name === 'admin' ? view.part : undefined} onsettings={() => ((linkFirst = true), (settings = true))} />
    {:else if view.name === 'proposal'}
      {#key view.id}<ProposalView id={view.id} />{/key}
    {:else if view.name === 'memory'}
      {#key view.id}<MemoryView id={view.id} />{/key}
    {:else}
      <Home />
    {/if}
  </main>
</div>

<div class="float">
  <UploadCard />
  <DownloadCards />
</div>

<div class="dock" data-bottom>
  {#if panel}
    <div class="pop panel" class:narrow={panel === 'notices'} role="dialog" aria-label={LABELS[panel]} bind:this={panelEl} out:leave>
      {#if panel === 'search'}
        <SearchPanel onpick={() => (panel = null)} />
      {:else}
        <NoticeList notices={notices.list} unreadOnly={prefs.unreadOnly} onunreadonly={(on) => prefs.setUnreadOnly(on)} muted={push.muted} onunmute={() => void push.unmute()} onopen={(n) => ((panel = null), void notices.open(n.id))} onreadall={() => void notices.read()} />
      {/if}
    </div>
  {/if}
  <Dock items={['new', 'search', 'notices', 'settings']} active={settings ? 'settings' : panel} unread={notices.unread} muted={push.muted} onpick={pick} />
</div>

{#if settings}<SettingsModal start={linkFirst ? 'link' : 'general'} onclosed={() => ((settings = false), (linkFirst = false))} />{/if}

<style>
  /* 쓰는 자리가 아래 막대에 가리지 않게 한다 */
  .shell { position: fixed; top: 0; right: 0; bottom: 0; left: var(--side); overflow-y: auto; scroll-padding-bottom: 120px; }
  .col { width: min(100%, calc(var(--page) + 2 * var(--gutter))); margin: 0 auto; padding: 0 var(--gutter); }
  .col.home, .col.wide { width: 100%; }
  header { display: flex; align-items: center; gap: 16px; min-height: 72px; padding-top: 14px; padding-bottom: 6px; }
  /* 페이지의 헤더는 바탕 없이 본문 위에 떠 있어 굴려도 지금 있는 곳이 보인다 */
  header.page { position: sticky; top: 0; z-index: 30; pointer-events: none; }
  header.page > :global(:not(.grow)) { pointer-events: auto; }
  .shell.page { scroll-padding-top: 76px; }
  main { padding-bottom: 140px; }
  /* 모바일처럼 경로와 페이지의 시작 사이를 띄운다 */
  main.page { padding-top: 24px; --fill: calc(100dvh - 236px); }
  .dock { position: fixed; left: var(--side); right: 0; bottom: 28px; z-index: 50; display: flex; flex-direction: column; align-items: center; gap: 14px; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
  .panel { width: min(var(--page), calc(100vw - var(--side) - 80px)); max-height: calc(100dvh - 150px); padding: 20px 24px; overflow-y: auto; transform-origin: 50% 100%; animation: pop-in var(--t-pop) var(--ease-pop); }
  .panel.narrow { width: 420px; padding: 10px; }
  .float { position: fixed; right: 28px; bottom: 28px; z-index: 45; display: flex; flex-direction: column; align-items: flex-end; gap: 12px; width: 380px; pointer-events: none; }
  .float > :global(*) { pointer-events: auto; }
  .float > :global(.cards) { width: 100%; }
  /* 아래 막대와 겹치는 폭 */
  @media (max-width: 1319.98px) {
    .float { bottom: 104px; }
  }
</style>
