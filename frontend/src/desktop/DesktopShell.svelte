<script lang="ts">
  import { untrack } from 'svelte';
  import { ApiError } from '../lib/api';
  import { rise } from '../lib/motion';
  import PageView from '../parts/PageView.svelte';
  import { crumbsOf } from '../shell/crumbs';
  import Home from '../shell/home/Home.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import Settings from '../shell/Settings.svelte';
  import { notices } from '../stores/notices.svelte';
  import { pages } from '../stores/pages.svelte';
  import { href, router } from '../stores/route.svelte';
  import AskPanel from '../shell/AskPanel.svelte';
  import RequestCards from '../shell/RequestCards.svelte';
  import UploadCard from '../shell/UploadCard.svelte';
  import { toast } from '../stores/toast.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';

  let panel = $state<'search' | 'notices' | 'ai' | null>(null);
  const LABELS = { search: '찾기', notices: '알림', ai: 'AI' };

  let panelEl: HTMLElement | undefined = $state();

  const view = $derived(router.current);
  const active = $derived<DockId | null>(panel ?? (view.name === 'home' || view.name === 'settings' ? view.name : null));

  function pick(id: DockId): void {
    if (id === 'search' || id === 'notices' || id === 'ai') panel = panel === id ? null : id;
    else if (id === 'home' || id === 'settings') {
      panel = null;
      router.go({ name: id });
    } else if (id === 'new') {
      panel = null;
      void create();
    }
  }

  $effect(() => {
    if (panel === 'notices') untrack(() => notices.show());
  });

  let creating = false;

  async function create(): Promise<void> {
    if (creating) return;
    creating = true;
    try {
      router.go({ name: 'page', id: (await pages.create()).id });
    } catch (e) {
      toast.show(e instanceof ApiError ? e.message : '페이지를 만들지 못했어요');
    } finally {
      creating = false;
    }
  }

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

<div class="shell" data-scroll>
  <header class:home={view.name === 'home'}>
    <a class="brand" href={href({ name: 'home' })} aria-label="donote 홈"><Logo /></a>
    {#if view.name !== 'home'}<Breadcrumb items={crumbsOf(view)} />{/if}
  </header>

  <main class={view.name}>
    {#if view.name === 'settings'}
      <Settings />
    {:else if view.name === 'page'}
      <PageView />
    {:else}
      <Home />
    {/if}
  </main>
</div>

<div class="float">
  <RequestCards onfollow={() => (panel = 'ai')} />
  <UploadCard />
</div>

<div class="dock" data-bottom>
  {#if panel}
    <div class="pop panel" class:narrow={panel === 'notices'} role="dialog" aria-label={LABELS[panel]} bind:this={panelEl} in:rise out:rise>
      {#if panel === 'ai'}
        <AskPanel onclose={closePanel} />
      {:else if panel === 'search'}
        <SearchPanel onpick={() => (panel = null)} />
      {:else}
        <NoticeList notices={notices.list} onopen={(n) => ((panel = null), void notices.open(n.id))} onreadall={() => void notices.read()} />
      {/if}
    </div>
  {/if}
  <Dock {active} unread={notices.unread} onpick={pick} />
</div>

<style>
  /* 쓰는 자리가 아래 막대에 가리지 않게 한다 */
  .shell { position: fixed; inset: 0; overflow-y: auto; scroll-padding-bottom: 120px; }
  header { display: flex; align-items: center; gap: 38px; min-height: 92px; padding: 14px 40px 0; flex-shrink: 0; }
  header.home { padding: 29px var(--gutter) 0; min-height: 124px; align-items: flex-start; }
  .brand { display: flex; align-items: center; min-height: 44px; border-radius: var(--rc); }
  main { padding: 0 40px 120px; }
  .home, .page, .settings { padding: 0 var(--gutter) 140px; }
  .page, .settings { width: min(100%, calc(var(--page) + 2 * var(--gutter))); margin: 0 auto; }
  .dock { position: fixed; left: 0; right: 0; bottom: 28px; z-index: 50; display: flex; flex-direction: column; align-items: center; gap: 14px; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
  .panel { width: min(var(--page), calc(100vw - 80px)); max-height: calc(100dvh - 150px); padding: 20px 24px; overflow-y: auto; }
  .panel.narrow { width: 420px; padding: 10px; }
  .float { position: fixed; right: 28px; bottom: 28px; z-index: 45; display: flex; flex-direction: column; align-items: flex-end; gap: 12px; width: 380px; pointer-events: none; }
  .float > :global(*) { pointer-events: auto; }
  .float > :global(.cards) { width: 100%; }
  @media (max-width: 1399.98px) {
    .float { bottom: 104px; }
  }
</style>
