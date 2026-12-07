import { ApiError, api } from '../lib/api';
import { trail, type PageNode, type Tree } from '../lib/page';

class Library {
  tree = $state.raw<Tree>({ rev: '', nodes: [] });
  state = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  error = $state('');
  #seq = 0;

  async load(): Promise<void> {
    if (this.state !== 'ready') this.state = 'loading';
    const seq = ++this.#seq;
    try {
      const tree = await api<Tree>('/api/pages');
      // 먼저 떠난 요청이 늦게 오면 버린다
      if (seq !== this.#seq) return;
      this.tree = tree;
      this.state = 'ready';
    } catch (e) {
      if (seq !== this.#seq) return;
      this.error = e instanceof ApiError ? e.message : '페이지를 불러오지 못했어요.';
      this.state = 'error';
    }
  }

  /** 홈에서 이 페이지까지 */
  trail(id: string): PageNode[] {
    return trail(this.tree.nodes, id);
  }

  clear(): void {
    this.#seq += 1;
    this.tree = { rev: '', nodes: [] };
    this.state = 'idle';
  }
}

export const library = new Library();
