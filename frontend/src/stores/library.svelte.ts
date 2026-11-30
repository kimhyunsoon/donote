import { ApiError, api } from '../lib/api';
import { find, type Tree, type TreeNode } from '../lib/tree';

class Library {
  tree = $state.raw<Tree>({ commit: null, nodes: [] });
  state = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  error = $state('');
  #seq = 0;

  async load(): Promise<void> {
    if (this.state !== 'ready') this.state = 'loading';
    const seq = ++this.#seq;
    try {
      const tree = await api<Tree>('/api/tree');
      // 먼저 떠난 요청이 늦게 오면 버린다
      if (seq !== this.#seq) return;
      this.tree = tree;
      this.state = 'ready';
    } catch (e) {
      if (seq !== this.#seq) return;
      this.error = e instanceof ApiError ? e.message : '문서를 불러오지 못했어요';
      this.state = 'error';
    }
  }

  find(path: string): TreeNode | null {
    return find(this.tree.nodes, path);
  }

  clear(): void {
    this.#seq += 1;
    this.tree = { commit: null, nodes: [] };
    this.state = 'idle';
  }
}

export const library = new Library();
