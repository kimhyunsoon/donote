<script lang="ts">
  import { untrack } from 'svelte';
  import DesktopShell from './desktop/DesktopShell.svelte';
  import { checkSession } from './lib/auth';
  import MobileShell from './mobile/MobileShell.svelte';
  import Login from './parts/Login.svelte';
  import Toast from './parts/Toast.svelte';
  import { calendar } from './stores/calendar.svelte';
  import { chat } from './stores/chat.svelte';
  import { docs } from './stores/docs.svelte';
  import { library } from './stores/library.svelte';
  import { router } from './stores/route.svelte';
  import { session } from './stores/session.svelte';
  import { viewport } from './stores/viewport.svelte';

  void checkSession();

  // load 가 읽는 값까지 따라가면 불러올 때마다 다시 불러온다
  $effect(() => {
    if (session.state !== 'in') return;
    untrack(() => {
      void library.load();
      void chat.load();
    });
  });

  $effect(() => {
    const view = router.docs;
    if (session.state === 'in' && view.name === 'doc') untrack(() => void docs.open(view.path));
  });

  $effect(() => {
    // 보는 달이 바뀔 때마다 그 달의 일정을 가져온다
    void calendar.cal.month;
    if (session.state === 'in' && router.current.name === 'calendar') untrack(() => void calendar.load());
  });

  // 커밋이 바뀌면 보이던 것도 새 내용으로 바꾼다
  let seen: string | null | undefined;
  $effect(() => {
    if (library.state !== 'ready') return;
    const { commit } = library.tree;
    if (commit === seen) return;
    const first = seen === undefined;
    seen = commit;
    if (first) return;
    untrack(() => {
      void docs.refresh();
      if (calendar.state !== 'idle') void calendar.load(true);
    });
  });
  // 다른 기기에서 시킨 작업도 돌아오면 이어서 보인다
  function onvisibilitychange(): void {
    if (document.visibilityState === 'visible' && session.state === 'in') void chat.load();
  }
</script>

<svelte:document {onvisibilitychange} />

{#if session.state === 'in'}
  {#if viewport.desktop}
    <DesktopShell />
  {:else}
    <MobileShell />
  {/if}
{:else if session.state === 'out'}
  <Login />
{:else if session.state === 'unreachable'}
  <div class="center">
    <p>서버에 연결할 수 없어요</p>
    <button class="btn-line" onclick={() => void checkSession()}>다시 시도</button>
  </div>
{/if}
<Toast />

<style>
  .center {
    height: 100dvh;
    display: flex;
    flex-direction: column;
    gap: 16px;
    align-items: center;
    justify-content: center;
  }
</style>
