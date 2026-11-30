import { calendar } from '../stores/calendar.svelte';
import { chat } from '../stores/chat.svelte';
import { docs } from '../stores/docs.svelte';
import { edits } from '../stores/edits.svelte';
import { library } from '../stores/library.svelte';
import { prompt } from '../stores/prompt.svelte';
import { refDocs } from '../stores/ref-docs.svelte';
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
  edits.clear();
  library.clear();
  docs.clear();
  calendar.clear();
  search.clear();
  chat.clear();
  refDocs.clear();
  prompt.clear();
  router.reset();
}
