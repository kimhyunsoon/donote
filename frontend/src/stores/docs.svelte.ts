import { ApiError, api } from '../lib/api';
import type { Doc } from '../lib/doc';

// 연 문서는 틀 바깥에 둔다. 틀이 바뀌어도 다시 불러오지 않는다
class Docs {
  path = $state<string | null>(null);
  doc = $state.raw<Doc | null>(null);
  state = $state<'idle' | 'loading' | 'ready' | 'missing' | 'error'>('idle');
  error = $state('');

  async open(path: string): Promise<void> {
    if (this.path === path && this.state !== 'error') return;
    this.path = path;
    this.doc = null;
    this.state = 'loading';
    await this.#fetch(path);
  }

  /** 보이던 내용을 둔 채 다시 불러온다 */
  async refresh(): Promise<void> {
    if (this.path !== null) await this.#fetch(this.path);
  }

  async retry(): Promise<void> {
    this.state = 'loading';
    await this.refresh();
  }

  async #fetch(path: string): Promise<void> {
    try {
      const doc = await api<Doc>(`/api/docs?path=${encodeURIComponent(path)}`);
      // 그사이 다른 문서를 열었으면 늦게 온 응답은 버린다
      if (this.path !== path) return;
      if (doc.rev !== this.doc?.rev || doc.path !== this.doc.path) this.doc = doc;
      this.state = 'ready';
    } catch (e) {
      if (this.path !== path) return;
      if (e instanceof ApiError && e.status === 404) {
        this.doc = null;
        this.state = 'missing';
        return;
      }
      this.error = e instanceof ApiError ? e.message : '문서를 불러오지 못했어요';
      if (this.doc === null) this.state = 'error';
    }
  }

  clear(): void {
    this.path = null;
    this.doc = null;
    this.state = 'idle';
  }
}

export const docs = new Docs();
