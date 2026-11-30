<script lang="ts">
  import { ApiError } from '../lib/api';
  import { login } from '../lib/auth';

  let username = $state('');
  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  async function submit(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    try {
      await login(username, password);
    } catch (err) {
      const wrong = err instanceof ApiError && err.status === 401;
      error = wrong
        ? '아이디 또는 비밀번호가 올바르지 않아요'
        : err instanceof ApiError
          ? err.message
          : '로그인하지 못했어요';
    } finally {
      busy = false;
    }
  }
</script>

<main>
  <form onsubmit={submit}>
    <h1><img src="/logo-text.webp" alt="donote" width="170" /></h1>
    <input bind:value={username} placeholder="아이디" aria-label="아이디" autocomplete="username" autocapitalize="none" required />
    <input bind:value={password} type="password" placeholder="비밀번호" aria-label="비밀번호" autocomplete="current-password" required />
    <button type="submit" class="btn-solid" disabled={busy}>로그인</button>
    <p class="error" role="alert">{error}</p>
  </form>
</main>

<style>
  main { height: 100dvh; overflow-y: auto; display: grid; place-items: center; }
  form { display: flex; flex-direction: column; gap: 10px; width: min(320px, 84vw); }
  h1 { display: flex; justify-content: center; margin-bottom: 18px; }
  img { display: block; filter: var(--logo-filter); }
  input {
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    padding: 0 14px;
    height: 46px;
  }
  .error { color: var(--danger); text-align: center; font-size: 0.9rem; min-height: 1.5em; }
</style>
