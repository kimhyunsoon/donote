<script lang="ts">
  import { untrack } from 'svelte';
  import DesktopShell from './desktop/DesktopShell.svelte';
  import { checkSession } from './lib/auth';
  import MobileShell from './mobile/MobileShell.svelte';
  import Login from './shell/Login.svelte';
  import OfflineScreen from './shell/OfflineScreen.svelte';
  import { ask } from './stores/ask.svelte';
  import { claude } from './stores/claude.svelte';
  import { library } from './stores/library.svelte';
  import { network } from './stores/network.svelte';
  import { notices } from './stores/notices.svelte';
  import { pages } from './stores/pages.svelte';
  import { places } from './stores/place.svelte';
  import './stores/back-place';
  import { push } from './stores/push.svelte';
  import { router } from './stores/route.svelte';
  import { session } from './stores/session.svelte';
  import { socket } from './stores/socket.svelte';
  import { sync } from './stores/sync.svelte';
  import { toast } from './stores/toast.svelte';
  import { uploads } from './stores/uploads.svelte';
  import { viewport } from './stores/viewport.svelte';
  import { visits } from './stores/visits.svelte';
  import { pageActions } from './stores/page-actions.svelte';
  import Referenced from './edit/Referenced.svelte';
  import Confirm from './ui/Confirm.svelte';
  import { viewer } from './stores/viewer.svelte';
  import Toast from './ui/Toast.svelte';
  import Viewer from './ui/Viewer.svelte';

  void checkSession();

  // 연결이 돌아오면 끊긴 동안 못 한 로그인 확인을 이어서 한다
  $effect(() => {
    if (!network.down && untrack(() => session.state) === 'unreachable') void checkSession();
  });

  // load 가 읽는 값까지 따라가면 불러올 때마다 다시 불러온다
  $effect(() => {
    if (session.state === 'in') untrack(() => void library.load());
  });

  $effect(() => {
    const view = router.current;
    if (session.state !== 'in') return;
    untrack(() => {
      places.moved();
      if (view.name === 'notice') void enter(view.id);
      else if (view.name === 'page') {
        void pages.open(view.id);
        visits.visit(view.id);
      }
      else pages.leave();
    });
  });

  // 주소 없이 켰으면 마지막으로 보던 자리로 간다. 열지 못하면 조용히 홈에 머문다
  $effect(() => {
    if (session.state === 'in') untrack(() => places.restore());
  });

  $effect(() => {
    void pages.state;
    void pages.id;
    untrack(() => places.opened());
  });

  // 스크롤하거나 쓰는 블럭을 옮기면 잠시 뒤에, 앱을 내리면 바로 자리를 적는다
  $effect(() => {
    const later = (): void => places.later();
    const now = (): void => places.note();
    const hidden = (): void => {
      if (document.visibilityState === 'hidden') now();
    };
    document.addEventListener('scroll', later, { capture: true, passive: true });
    document.addEventListener('focusin', later);
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', now);
    return () => {
      document.removeEventListener('scroll', later, { capture: true });
      document.removeEventListener('focusin', later);
      document.removeEventListener('visibilitychange', hidden);
      window.removeEventListener('pagehide', now);
    };
  });

  /** 알림의 주소는 남기지 않고 그 페이지로 간다 */
  async function enter(id: number): Promise<void> {
    router.replace({ name: 'home' });
    if (!(await notices.open(id))) toast.show('지난 알림이라 열 수 없어요.');
  }

  $effect(() => {
    if (session.state === 'in') untrack(() => void push.load());
  });

  $effect(() => {
    const on = session.state === 'in';
    untrack(() => (on ? claude.start() : claude.stop()));
  });

  // 다른 곳의 변경을 받는다
  $effect(() => {
    const on = session.state === 'in';
    untrack(() => (on ? socket.start() : socket.stop()));
  });

  $effect(() => {
    if (!network.down) untrack(() => socket.wake());
  });

  // 끊긴 동안 보내지 못한 글을 이어서 보낸다
  $effect(() => {
    if (!network.down && session.state === 'in') untrack(() => {
      pages.resume();
      uploads.resume(ask);
    });
  });

  function onbeforeunload(e: BeforeUnloadEvent): void {
    if (pages.dirty) e.preventDefault();
  }

  function onvisibilitychange(): void {
    if (document.visibilityState !== 'visible' || session.state !== 'in') return;
    sync.all();
    socket.wake();
    claude.wake();
  }

  const blocked = $derived(network.down || session.state === 'unreachable');
</script>

<svelte:document {onvisibilitychange} />
<svelte:window {onbeforeunload} onpagehide={() => pages.hide()} />

<!-- 연결이 없는 동안에도 쓰던 글이 남게 화면은 그대로 두고 덮는다 -->
<div inert={blocked}>
  {#if session.state === 'in'}
    {#if viewport.desktop}
      <DesktopShell />
    {:else}
      <MobileShell />
    {/if}
  {:else if session.state === 'out'}
    <Login />
  {/if}
</div>
{#if blocked}<OfflineScreen />{/if}
{#if session.state === 'in' && viewer.key !== null}<Viewer />{/if}
{#if pageActions.referenced}<Referenced list={pageActions.referenced} onclosed={() => (pageActions.referenced = null)} />{/if}
<Confirm />
<Toast />
