import { ApiError, api } from '../lib/api';
import type { Page } from '../lib/page';

// 연 페이지는 틀 바깥에 둔다. 틀이 바뀌어도 다시 불러오지 않는다
class Pages {
  id = $state<string | null>(null);
  state = $state<'idle' | 'loading' | 'ready' | 'missing' | 'error'>('idle');
  error = $state('');
  page = $state.raw<Page | null>(null);
  #seq = 0;

  async open(id: string): Promise<void> {
    if (this.id === id && this.state !== 'error') return;
    this.id = id;
    this.page = null;
    this.state = 'loading';
    await this.#fetch(id);
  }

  /** 보이던 내용을 둔 채 다시 불러온다 */
  async refresh(): Promise<void> {
    if (this.id !== null) await this.#fetch(this.id);
  }

  async retry(): Promise<void> {
    this.state = 'loading';
    await this.refresh();
  }

  async #fetch(id: string): Promise<void> {
    const seq = ++this.#seq;
    const late = (): boolean => this.id !== id || this.#seq !== seq;
    try {
      const page = await api<Page>(`/api/pages/${encodeURIComponent(id)}`);
      // 그사이 다른 페이지를 열었거나 다시 불러왔으면 늦게 온 응답은 버린다
      if (late()) return;
      this.page = page;
      this.state = 'ready';
    } catch (e) {
      if (late()) return;
      if (e instanceof ApiError && e.status === 404) {
        this.page = null;
        this.state = 'missing';
        return;
      }
      this.error = e instanceof ApiError ? e.message : '페이지를 불러오지 못했어요';
      if (this.page === null) this.state = 'error';
    }
  }

  clear(): void {
    this.#seq += 1;
    this.id = null;
    this.page = null;
    this.state = 'idle';
  }
}

export const pages = new Pages();
