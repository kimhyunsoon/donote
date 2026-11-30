import { ApiError, api } from '../lib/api';
import { find, type Tree, type TreeNode } from '../lib/tree';

class Library {
  tree = $state.raw<Tree>({ commit: null, nodes: [] });
  state = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  error = $state('');
  query = $state('');

  async load(): Promise<void> {
    if (this.state !== 'ready') this.state = 'loading';
    try {
      this.tree = await api<Tree>('/api/tree');
      this.state = 'ready';
    } catch (e) {
      this.error = e instanceof ApiError ? e.message : '문서를 불러오지 못했어요';
      this.state = 'error';
    }
  }

  find(path: string): TreeNode | null {
    return find(this.tree.nodes, path);
  }

  clear(): void {
    this.tree = { commit: null, nodes: [] };
    this.state = 'idle';
    this.query = '';
  }
}

export const library = new Library();
