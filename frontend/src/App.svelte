<script lang="ts">
  import { untrack } from 'svelte';
  import DesktopShell from './desktop/DesktopShell.svelte';
  import { checkSession } from './lib/auth';
  import MobileShell from './mobile/MobileShell.svelte';
  import Login from './parts/Login.svelte';
  import Toast from './parts/Toast.svelte';
  import { library } from './stores/library.svelte';
  import { session } from './stores/session.svelte';
  import { viewport } from './stores/viewport.svelte';

  void checkSession();

  // load 가 읽는 값까지 따라가면 불러올 때마다 다시 불러온다
  $effect(() => {
    if (session.state === 'in') untrack(() => void library.load());
  });
</script>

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
