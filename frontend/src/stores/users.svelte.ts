import { api } from '../lib/api';

export interface User {
  id: number;
  username: string;
}

// 부를 수 있는 사용자
class Users {
  list = $state.raw<User[]>([]);

  async load(): Promise<void> {
    this.list = await api<{ users: User[] }>('/api/users').then((r) => r.users, () => this.list);
  }

  clear(): void {
    this.list = [];
  }
}

export const users = new Users();
