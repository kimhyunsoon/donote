import { api } from '../lib/api';

/** 입력이 이만큼(ms) 멈추면 찾는다 */
const WAIT = 200;

/** PC 트리를 거르는 찾기. 제목, 본문, 표의 칸, 파일 이름에 든 페이지를 서버에서 받는다 */
class TreeFilter {
  query = $state('');
  /** 찾은 페이지. null 이면 아직 받지 못했다 */
  ids = $state.raw<Set<string> | null>(null);
  failed = $state(false);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #asked = 0;

  get active(): boolean {
    return this.query.trim() !== '';
  }

  set(query: string, composing = false): void {
    this.query = query;
    clearTimeout(this.#timer);
    this.#asked += 1;
    if (!this.active) {
      this.ids = null;
      this.failed = false;
      return;
    }
    // 한글을 조합하는 동안은 찾지 않고 조합이 끝나면 다시 부른다
    if (composing) return;
    this.#timer = setTimeout(() => void this.#run(), WAIT);
  }

  /** 문서가 바뀌었을 때 같은 말로 다시 찾는다 */
  refresh(): void {
    if (this.active) this.set(this.query);
  }

  clear(): void {
    this.set('');
  }

  async #run(): Promise<void> {
    const asked = ++this.#asked;
    try {
      const res = await api<{ ids: string[] }>(`/api/search?all=1&q=${encodeURIComponent(this.query)}`);
      if (asked !== this.#asked) return;
      this.ids = new Set(res.ids);
      this.failed = false;
    } catch {
      if (asked !== this.#asked) return;
      this.ids = new Set();
      this.failed = true;
    }
  }
}

export const treeFilter = new TreeFilter();
