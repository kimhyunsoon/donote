import { api } from '../lib/api';
import type { Doc } from '../lib/doc';
import { library } from './library.svelte';

interface Entry {
  commit: string | null;
  doc: Doc | null;
}

// 답변에 딸린 문서 카드의 내용. 커밋이 바뀌면 다시 불러온다
class RefDocs {
  #entries = $state.raw<Record<string, Entry>>({});
  #asked = new Map<string, string | null>();

  get(path: string): Doc | null {
    return this.#entries[path]?.doc ?? null;
  }

  async load(path: string): Promise<void> {
    const { commit } = library.tree;
    if (this.#asked.get(path) === commit) return;
    this.#asked.set(path, commit);
    try {
      const doc = await api<Doc>(`/api/docs?path=${encodeURIComponent(path)}`);
      if (this.#asked.get(path) === commit) this.#entries = { ...this.#entries, [path]: { commit, doc } };
    } catch {
      // 카드는 제목만 보인다
      if (this.#asked.get(path) === commit) this.#asked.delete(path);
    }
  }

  clear(): void {
    this.#entries = {};
    this.#asked.clear();
  }
}

export const refDocs = new RefDocs();
