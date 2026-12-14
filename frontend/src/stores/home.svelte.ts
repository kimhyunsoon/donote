import { api } from '../lib/api';
import type { FileMeta } from '../lib/files';
import type { Block, PageName, Table } from '../lib/page';
import { pages } from './pages.svelte';

/** 페이지의 앞부분 */
export interface Preview extends PageName {
  at: string | null;
  blocks: Block[];
  /** 앞의 몇 행과 숫자 열의 합계 */
  tables: Record<string, (Omit<Table, 'rev'> & { sums: Record<string, number> }) | null>;
}

interface Data {
  pages: Record<string, Preview>;
  files: Record<string, FileMeta>;
  users: Record<string, string>;
}

class Home {
  data = $state.raw<Data>({ pages: {}, files: {}, users: {} });
  #seq = 0;

  async load(): Promise<void> {
    const seq = ++this.#seq;
    await pages.settled();
    // 읽지 못하면 이름만 보인다
    const data = await api<Data>('/api/home').catch(() => null);
    if (data && seq === this.#seq) this.data = data;
  }

  clear(): void {
    this.#seq += 1;
    this.data = { pages: {}, files: {}, users: {} };
  }
}

export const home = new Home();
