import { ApiError, api } from '../lib/api';
import type { SearchHit } from '../lib/page';

const WAIT = 180;

class Search {
  query = $state('');
  /** null 이면 아직 찾지 않음 */
  hits = $state.raw<SearchHit[] | null>(null);
  error = $state('');
  #timer: ReturnType<typeof setTimeout> | undefined;

  get active(): boolean {
    return this.query.trim() !== '';
  }

  set(query: string): void {
    this.query = query;
    clearTimeout(this.#timer);
    if (!this.active) {
      this.hits = null;
      this.error = '';
      return;
    }
    this.#timer = setTimeout(() => void this.#run(query), WAIT);
  }

  async #run(query: string): Promise<void> {
    try {
      const res = await api<{ results: SearchHit[] }>(`/api/search?q=${encodeURIComponent(query)}`);
      if (this.query !== query) return;
      this.hits = res.results;
      this.error = '';
    } catch (e) {
      if (this.query !== query) return;
      this.hits = [];
      this.error = e instanceof ApiError ? e.message : '찾지 못했어요.';
    }
  }

  clear(): void {
    this.set('');
  }
}

export const search = new Search();
