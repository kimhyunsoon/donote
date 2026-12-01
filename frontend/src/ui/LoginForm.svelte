<script lang="ts">
  import Button from './Button.svelte';
  import Logo from './Logo.svelte';
  import TextField from './TextField.svelte';

  interface Props {
    busy?: boolean;
    error?: string;
    onsubmit: (username: string, password: string) => void;
  }
  let { busy = false, error = '', onsubmit }: Props = $props();

  let username = $state('');
  let password = $state('');
</script>

<form
  onsubmit={(e) => {
    e.preventDefault();
    if (!busy) onsubmit(username, password);
  }}
>
  <h1><Logo size={44} /></h1>
  <TextField label="아이디" name="username" bind:value={username} autocomplete="username" autocapitalize="none" required />
  <TextField label="비밀번호" name="password" type="password" bind:value={password} autocomplete="current-password" required />
  <Button variant="primary" type="submit" disabled={busy}>로그인</Button>
  <p class="danger" role="alert">{error}</p>
</form>

<style>
  form { display: flex; flex-direction: column; gap: 12px; width: min(340px, 100%); }
  h1 { display: flex; justify-content: center; margin-bottom: 22px; }
  form :global(button) { min-height: 46px; border-radius: var(--r2); }
  p { min-height: 1.65em; text-align: center; font-size: var(--fs-menu); }
</style>
