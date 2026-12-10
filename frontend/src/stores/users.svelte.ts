import { ApiError, api } from '../lib/api';
import { own } from '../lib/page';
import { session } from './session.svelte';

export interface User {
  id: number;
  name: string;
  /** 프로필 이모지. 없으면 기본 모양 */
  emoji?: string | null;
}

/** 이름이 겹치거나 쓸 수 없을 때의 문구 */
const REFUSED: Record<string, string> = {
  name_taken: '다른 사람이 쓰는 이름이에요.',
  invalid_name: '이름은 1~20자로 쓰고 @ 로 시작할 수 없어요.',
};

// 부를 수 있는 사용자. 보이는 이름은 이 목록이 정본이고 문서와 함께 온 이름은 목록에 없을 때만 쓴다
class Users {
  list = $state.raw<User[]>([]);
  #names = $derived(new Map(this.list.map((u) => [u.id, u.name])));

  async load(): Promise<void> {
    this.list = await api<{ users: User[] }>('/api/users').then((r) => r.users, () => this.list);
    // 다른 기기에서 바꾼 내 프로필도 맞춘다
    const me = this.list.find((u) => u.id === session.id);
    if (me) session.emoji = me.emoji ?? null;
  }

  name(names: Record<string, string>, id: number): string | undefined {
    return this.#names.get(id) ?? own(names, String(id));
  }

  /** 내 이름을 바꾼다. 거절되면 그 까닭 */
  async rename(name: string): Promise<{ name: string } | { error: string }> {
    try {
      return await api<{ name: string }>('/api/auth/name', { method: 'POST', body: JSON.stringify({ name }) });
    } catch (e) {
      if (e instanceof ApiError && e.code in REFUSED) return { error: REFUSED[e.code] as string };
      if (e instanceof ApiError) return { error: e.status === 0 ? e.message : '이름을 바꾸지 못했어요.' };
      throw e;
    }
  }

  /** 내 프로필 이모지를 바꾸거나(null 이면) 없앤다. 바뀐 값 */
  async setEmoji(emoji: string | null): Promise<string | null> {
    const got = await api<{ emoji: string | null }>('/api/auth/emoji', { method: 'POST', body: JSON.stringify({ emoji }) });
    this.list = this.list.map((u) => (u.id === session.id ? { ...u, emoji: got.emoji } : u));
    session.emoji = got.emoji;
    return got.emoji;
  }

  clear(): void {
    this.list = [];
  }
}

export const users = new Users();
