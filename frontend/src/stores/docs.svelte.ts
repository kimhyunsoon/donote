import { ApiError, api } from '../lib/api';
import type { Doc } from '../lib/doc';
import { applyEdit, type Edit } from '../lib/edits';
import { pending } from './pending.svelte';

// 연 문서는 틀 바깥에 둔다. 틀이 바뀌어도 다시 불러오지 않는다
class Docs {
  path = $state<string | null>(null);
  state = $state<'idle' | 'loading' | 'ready' | 'missing' | 'error'>('idle');
  error = $state('');
  /** 서버에서 받은 내용 */
  #base = $state.raw<Doc | null>(null);
  /** 화면에 보일 내용. 아직 저장 중인 수정을 얹었다 */
  readonly doc = $derived.by(() => {
    const base = this.#base;
    return base && pending.list.filter((e) => e.path === base.path).reduce(applyEdit, base);
  });
  #seq = 0;

  async open(path: string): Promise<void> {
    if (this.path === path && this.state !== 'error') return;
    this.path = path;
    this.#base = null;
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

  /** 수정이 저장되었다. 보낼 때의 내용을 아직 보고 있으면 결과를 그대로 이어 쓴다 */
  settle(edit: Edit, sent: string, rev: string): void {
    const base = this.#base;
    if (base?.path !== edit.path || base.rev === rev) return;
    // 저장하기 전에 떠난 요청이 늦게 와서 옛 내용으로 덮지 않게 한다
    this.#seq += 1;
    const next = applyEdit(base, edit);
    if (base.rev === sent && rev !== '' && next !== base) this.#base = { ...next, rev };
    else void this.refresh();
  }

  async #fetch(path: string): Promise<void> {
    const seq = ++this.#seq;
    const late = (): boolean => this.path !== path || this.#seq !== seq;
    try {
      const doc = await api<Doc>(`/api/docs?path=${encodeURIComponent(path)}`);
      // 그사이 다른 문서를 열었거나 다시 불러왔으면 늦게 온 응답은 버린다
      if (late()) return;
      if (doc.rev !== this.#base?.rev || doc.path !== this.#base.path) this.#base = doc;
      this.state = 'ready';
    } catch (e) {
      if (late()) return;
      if (e instanceof ApiError && e.status === 404) {
        this.#base = null;
        this.state = 'missing';
        return;
      }
      this.error = e instanceof ApiError ? e.message : '문서를 불러오지 못했어요';
      if (this.#base === null) this.state = 'error';
    }
  }

  clear(): void {
    this.path = null;
    this.#base = null;
    this.state = 'idle';
  }
}

export const docs = new Docs();
