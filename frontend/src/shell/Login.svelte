<script lang="ts">
  import { ApiError } from '../lib/api';
  import { login } from '../lib/auth';
  import LoginForm from '../ui/LoginForm.svelte';

  let error = $state('');
  let busy = $state(false);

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

<main><LoginForm {busy} {error} onsubmit={(u, p) => void submit(u, p)} /></main>

<style>
  main { height: 100dvh; overflow-y: auto; display: grid; place-items: center; padding: 24px; justify-items: center; }
</style>
