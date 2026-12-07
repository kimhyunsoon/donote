import { ApiError, api } from '../lib/api';
import { own } from '../lib/page';

export interface User {
  id: number;
  name: string;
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

  clear(): void {
    this.list = [];
  }
}

export const users = new Users();
