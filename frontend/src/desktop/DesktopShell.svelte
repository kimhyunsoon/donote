<script lang="ts">
  import { ApiError } from '../lib/api';
  import PageView from '../parts/PageView.svelte';
  import { crumbsOf } from '../shell/crumbs';
  import PageList from '../shell/PageList.svelte';
  import SearchPanel from '../shell/SearchPanel.svelte';
  import Settings from '../shell/Settings.svelte';
  import { library } from '../stores/library.svelte';
  import { pages } from '../stores/pages.svelte';
  import { href, router } from '../stores/route.svelte';
  import { toast } from '../stores/toast.svelte';
  import Breadcrumb from '../ui/Breadcrumb.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Logo from '../ui/Logo.svelte';
  import NoticeList from '../ui/NoticeList.svelte';

  let panel = $state<'search' | 'notices' | null>(null);
  let panelEl: HTMLElement | undefined = $state();

  const view = $derived(router.current);
  const active = $derived<DockId | null>(panel ?? (view.name === 'home' || view.name === 'settings' ? view.name : null));

  function pick(id: DockId): void {
    if (id === 'search' || id === 'notices') panel = panel === id ? null : id;
    else if (id === 'home' || id === 'settings') {
      panel = null;
      router.go({ name: id });
    } else if (id === 'new') {
      panel = null;
      void create();
    }
  }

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
    if (panel && !panelEl?.contains(t) && !t.closest('[data-dock]')) panel = null;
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
      <p class="sub cap-home">페이지</p>
      <PageList nodes={library.tree.nodes} />
    {/if}
  </main>
</div>

<div class="dock">
  {#if panel}
    <div class="pop panel" class:narrow={panel === 'notices'} role="dialog" aria-label={panel === 'search' ? '찾기' : '알림'} bind:this={panelEl}>
      {#if panel === 'search'}
        <SearchPanel onpick={() => (panel = null)} />
      {:else}
        <NoticeList notices={[]} onopen={() => {}} onreadall={() => {}} />
      {/if}
    </div>
  {/if}
  <Dock {active} unread={0} off={['ai']} onpick={pick} />
</div>

<style>
  .shell { position: fixed; inset: 0; overflow-y: auto; }
  header { display: flex; align-items: center; gap: 38px; min-height: 92px; padding: 14px 40px 0; flex-shrink: 0; }
  header.home { padding: 29px var(--gutter) 0; min-height: 124px; align-items: flex-start; }
  .brand { display: flex; align-items: center; min-height: 44px; border-radius: var(--rc); }
  main { padding: 0 40px 120px; }
  .home, .page, .settings { padding: 0 var(--gutter) 140px; }
  .page, .settings { width: min(100%, calc(var(--page) + 2 * var(--gutter))); margin: 0 auto; }
  .home > :global(ul) { max-width: 560px; }
  .cap-home { margin-bottom: 14px; }
  .dock { position: fixed; left: 0; right: 0; bottom: 28px; z-index: 50; display: flex; flex-direction: column; align-items: center; gap: 14px; pointer-events: none; }
  .dock > :global(*) { pointer-events: auto; }
  .panel { width: min(var(--page), calc(100vw - 80px)); max-height: calc(100dvh - 150px); padding: 20px 24px; overflow-y: auto; animation: rise 0.14s ease-out; }
  .panel.narrow { width: 420px; padding: 10px; }
  @keyframes rise { from { opacity: 0; transform: translateY(8px); } }
</style>
