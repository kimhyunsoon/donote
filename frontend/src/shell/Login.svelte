<script lang="ts">
  import { ApiError } from '../lib/api';
  import { login } from '../lib/auth';
  import { onMount } from 'svelte';
  import { downloadInstaller, installerVersion } from '../lib/desktop';
  import Button from '../ui/Button.svelte';
  import LoginForm from '../ui/LoginForm.svelte';

  let error = $state('');
  let busy = $state(false);
  /** 윈도우나 맥 브라우저에서 받을 수 있는 데스크톱 앱의 버전. 없으면 받기를 보이지 않는다 */
  let installer = $state<string>();

  onMount(() => {
    void installerVersion().then((v) => (installer = v));
  });

  async function submit(username: string, password: string): Promise<void> {
    busy = true;
    error = '';
    try {
      await login(username, password);
    } catch (e) {
      const wrong = e instanceof ApiError && e.status === 401;
      error = wrong ? '아이디 또는 비밀번호가 올바르지 않아요.' : e instanceof ApiError ? e.message : '로그인하지 못했어요.';
    } finally {
      busy = false;
    }
  }
</script>

<main>
  <div class="col">
    <LoginForm {busy} {error} onsubmit={(u, p) => void submit(u, p)} />
    {#if installer !== undefined}
      <div class="app"><Button small variant="ghost" icon="download-simple" onclick={downloadInstaller}>데스크톱 앱 다운로드</Button></div>
    {/if}
  </div>
</main>

<style>
  main { height: 100dvh; overflow-y: auto; display: grid; place-items: center; padding: 24px; justify-items: center; }
  .col { display: flex; flex-direction: column; align-items: center; width: min(340px, 100%); }
  .app { margin-top: -10px; }
  .app :global(button) { color: var(--sub); }
</style>
