import { api } from '../lib/api';
import type { PageName } from '../lib/page';

// 이 계정이 최근에 연 페이지. 서버에 남아 다른 기기에서도 같다
class Visits {
  list = $state.raw<PageName[]>([]);
  #seq = 0;

  async load(): Promise<void> {
    const seq = ++this.#seq;
    const got = await api<{ pages: PageName[] }>('/api/visits').catch(() => null);
    if (got && seq === this.#seq) this.list = got.pages;
  }

  /** 남기지 못해도 페이지는 열린다 */
  visit(id: string): void {
    void api('/api/visits', { method: 'POST', body: JSON.stringify({ page: id }) }).catch(() => undefined);
  }

  clear(): void {
    this.#seq += 1;
    this.list = [];
  }
}

export const visits = new Visits();
