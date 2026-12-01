<script lang="ts">
  import { untrack } from 'svelte';
  import DesktopShell from './desktop/DesktopShell.svelte';
  import { checkSession } from './lib/auth';
  import MobileShell from './mobile/MobileShell.svelte';
  import Login from './shell/Login.svelte';
  import OfflineScreen from './shell/OfflineScreen.svelte';
  import { docs } from './stores/docs.svelte';
  import { library } from './stores/library.svelte';
  import { network } from './stores/network.svelte';
  import { router } from './stores/route.svelte';
  import { session } from './stores/session.svelte';
  import { viewport } from './stores/viewport.svelte';
  import Confirm from './ui/Confirm.svelte';
  import Toast from './ui/Toast.svelte';

  void checkSession();

  // 연결이 돌아오면 끊긴 동안 못 한 로그인 확인을 이어서 한다
  $effect(() => {
    if (network.online && untrack(() => session.state) === 'unreachable') void checkSession();
  });

  // load 가 읽는 값까지 따라가면 불러올 때마다 다시 불러온다
  $effect(() => {
    if (session.state === 'in') untrack(() => void library.load());
  });

  $effect(() => {
    const view = router.current;
    if (session.state === 'in' && view.name === 'doc') untrack(() => void docs.open(view.path));
  });

  // 커밋이 바뀌면 보이던 것도 새 내용으로 바꾼다
  let seen: string | null | undefined;
  $effect(() => {
    if (library.state !== 'ready') return;
    const { commit } = library.tree;
    if (commit === seen) return;
    const first = seen === undefined;
    seen = commit;
    if (!first) untrack(() => void docs.refresh());
  });

  function onvisibilitychange(): void {
    if (document.visibilityState === 'visible' && session.state === 'in') void library.load();
  }

  const blocked = $derived(!network.online || session.state === 'unreachable');
</script>

<svelte:document {onvisibilitychange} />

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
<Confirm />
<Toast />
