import { ask } from '../stores/ask.svelte';
import { home } from '../stores/home.svelte';
import { library } from '../stores/library.svelte';
import { notices } from '../stores/notices.svelte';
import { pages } from '../stores/pages.svelte';
import { push } from '../stores/push.svelte';
import { requests } from '../stores/requests.svelte';
import { router } from '../stores/route.svelte';
import { visits } from '../stores/visits.svelte';
import { search } from '../stores/search.svelte';
import { session } from '../stores/session.svelte';
import { users } from '../stores/users.svelte';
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

/** 저장하지 못한 글이 있으면 로그아웃하지 않고 false */
export async function logout(): Promise<boolean> {
  if (!(await pages.flush())) return false;
  await push.forget();
  await api('/api/auth/logout', { method: 'POST' });
  session.expire();
  ask.clear();
  home.clear();
  requests.clear();
  library.clear();
  notices.clear();
  users.clear();
  pages.clear();
  search.clear();
  visits.clear();
  router.reset();
  return true;
}
