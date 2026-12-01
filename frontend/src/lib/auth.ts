import { library } from '../stores/library.svelte';
import { pages } from '../stores/pages.svelte';
import { router } from '../stores/route.svelte';
import { search } from '../stores/search.svelte';
import { session } from '../stores/session.svelte';
import { ApiError, api } from './api';

interface Me {
  id: number;
  username: string;
}

export async function checkSession(): Promise<void> {
  session.state = 'checking';
  try {
    session.enter((await api<Me>('/api/auth/me')).username);
  } catch (e) {
    if (!(e instanceof ApiError) || e.status !== 401) session.state = 'unreachable';
  }
}

export async function login(username: string, password: string): Promise<void> {
  const me = await api<Me>('/api/auth/login', {
    method: 'POST',
    body: JSON.stringify({ username, password }),
  });
  session.enter(me.username);
}

export async function logout(): Promise<void> {
  await api('/api/auth/logout', { method: 'POST' });
  session.expire();
  library.clear();
  pages.clear();
  search.clear();
  router.reset();
}
