import { ApiError, api } from '../lib/api';
import { isBlank, newId } from '../lib/blocks';
import type { Page, PageName } from '../lib/page';
import { randomEmoji } from '../icons/emoji';
import { Editor } from './editor.svelte';
import { library } from './library.svelte';

/** 다 저장하고 떠난 페이지를 이만큼 남겨 둔다 */
const RECENT = 8;

// 연 페이지는 틀 바깥에 둔다. 틀이 바뀌어도 다시 불러오지 않고, 보내지 못한 글도 남는다
class Pages {
  id = $state<string | null>(null);
  state = $state<'idle' | 'loading' | 'ready' | 'missing' | 'error'>('idle');
  error = $state('');
  /** 지금 페이지의 편집. 열 수 없는 페이지면 null */
  editor = $state.raw<Editor | null>(null);
  /** 방금 만든 페이지. 열리면 제목에 커서를 둔다 */
  fresh: string | null = null;
  /** 새로 만든 페이지. 비운 채 떠나면 지운다 */
  #scratch = new Set<string>();
  #broken = $state.raw<Page | null>(null);
  #kept = new Map<string, Editor>();
  /** 다 저장하고 떠난 페이지. 다시 열면 받기를 기다리지 않고 바로 그린 뒤 새 내용을 받는다 */
  #recent = new Map<string, Editor>();
  /** 지금 페이지를 받기를 기다리지 않고 바로 그렸다 */
  instant = false;
  #leaving: Promise<unknown> = Promise.resolve();
  #seq = 0;

  /** 지금 페이지의 이름과 위치 */
  get page(): Page | null {
    const e = this.editor;
    return e ? { ...e.page, title: e.title.trim(), icon: e.icon, tables: { ...e.page.tables, ...e.tables } } : this.#broken;
  }

  async open(id: string): Promise<void> {
    if (this.id === id && this.state !== 'error') return;
    this.leave();
    this.id = id;
    const kept = this.#kept.get(id) ?? this.#revive(id);
    this.instant = kept !== undefined;
    this.editor = kept ?? null;
    this.state = kept ? 'ready' : 'loading';
    await this.#fetch(id);
  }

  /** 보던 페이지를 떠난다. 남은 글을 보내고 커밋하게 한다 */
  leave(): void {
    const e = this.editor;
    this.#seq += 1;
    this.id = null;
    this.editor = null;
    this.#broken = null;
    this.state = 'idle';
    if (!e) return;
    this.#leaving = Promise.all([this.#leaving, this.#close(e)]);
  }

  async #close(e: Editor): Promise<void> {
    const done = await e.flush();
    if (this.#scratch.delete(e.id) && done && e.title.trim() === '' && e.blocks.every(isBlank) && this.id !== e.id) {
      await this.#discard(e.id);
      return;
    }
    if (e.touched) {
      e.touched = false;
      await api(`/api/pages/${e.id}/leave`, { method: 'POST' }).catch(() => (e.touched = true));
    }
    // 다시 열었거나 보내지 못한 글이 있으면 둔다
    if (done && this.editor !== e && this.#kept.get(e.id) === e) this.#rest(e);
  }

  #rest(e: Editor): void {
    this.#kept.delete(e.id);
    this.#recent.delete(e.id);
    this.#recent.set(e.id, e);
    for (const [id, old] of this.#recent) {
      if (this.#recent.size <= RECENT) break;
      this.#recent.delete(id);
      old.close();
    }
  }

  #revive(id: string): Editor | undefined {
    const e = this.#recent.get(id);
    if (!e) return undefined;
    this.#recent.delete(id);
    this.#kept.set(id, e);
    return e;
  }

  /** 떠난 페이지에서 올리던 것을 모두 놓았다 */
  #landed(e: Editor): void {
    if (this.editor !== e) this.#leaving = Promise.all([this.#leaving, this.#close(e)]);
  }

  #forget(id: string): void {
    this.#kept.get(id)?.close();
    this.#kept.delete(id);
    this.#recent.get(id)?.close();
    this.#recent.delete(id);
  }

  /** 떠난 페이지의 저장이 끝날 때까지 */
  settled(): Promise<unknown> {
    return this.#leaving;
  }

  /** 연 페이지와 보내지 못한 글이 남은 페이지 */
  ids(): string[] {
    return [...new Set([...(this.id === null ? [] : [this.id]), ...this.#kept.keys()])];
  }

  /** 페이지 이름이 이 페이지에 보이는지 */
  mentions(id: string, page: string): boolean {
    return this.#kept.get(id)?.mentions(page) ?? id === page;
  }

  /** 보이던 내용을 둔 채 다시 불러온다. 이미 본 rev 면 읽지 않는다 */
  async reload(id: string, rev?: string | null): Promise<void> {
    if (id === this.id) return this.#fetch(id, rev ?? undefined);
    try {
      await this.#kept.get(id)?.refresh(rev ?? undefined);
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) this.#lost(id);
    }
  }

  async retry(): Promise<void> {
    this.state = 'loading';
    if (this.id !== null) await this.#fetch(this.id);
  }

  /** 지워진 페이지. 쓰던 글이 있으면 화면에 남긴다 */
  #lost(id: string): void {
    const e = this.#kept.get(id);
    if (e && (e.dirty || e.writing !== null)) {
      e.lose();
      return;
    }
    this.#forget(id);
    if (this.id !== id) return;
    this.editor = null;
    this.#broken = null;
    this.state = 'missing';
  }

  async #fetch(id: string, rev?: string): Promise<void> {
    const seq = ++this.#seq;
    const late = (): boolean => this.id !== id || this.#seq !== seq;
    try {
      if (this.editor) {
        await this.editor.refresh(rev);
        return;
      }
      const page = await api<Page>(`/api/pages/${encodeURIComponent(id)}`);
      // 그사이 다른 페이지를 열었거나 다시 불러왔으면 늦게 온 응답은 버린다
      if (late()) return;
      if (page.blocks === null) this.#broken = page;
      else {
        const e = new Editor(page, () => void library.load(), () => this.#lost(id), () => this.#landed(e));
        this.editor = e;
        this.#kept.set(id, e);
      }
      this.state = 'ready';
    } catch (e) {
      if (late()) return;
      if (e instanceof ApiError && e.status === 404) {
        this.#lost(id);
        return;
      }
      this.error = e instanceof ApiError ? e.message : '페이지를 불러오지 못했어요.';
      if (this.page === null) this.state = 'error';
    }
  }

  /** 새 페이지를 맨 위의 끝이나 parent 의 끝에 만든다. 비운 채 떠나면 지운다. 만들지 못하면 ApiError */
  async create(parent?: string): Promise<PageName> {
    const name: PageName = { id: newId('p'), title: '', icon: randomEmoji() };
    if (parent !== undefined) await this.#kept.get(parent)?.flush();
    await api('/api/pages', { method: 'POST', body: JSON.stringify(parent === undefined ? name : { ...name, parent }) });
    if (parent !== undefined) void this.reload(parent);
    void library.load();
    this.fresh = name.id;
    this.#scratch.add(name.id);
    return name;
  }

  /** 비운 채 떠난 새 페이지. 지우지 못하면 그대로 둔다 */
  async #discard(id: string): Promise<void> {
    try {
      await api(`/api/pages/${id}`, { method: 'DELETE' });
    } catch {
      return;
    }
    this.#forget(id);
    void library.load();
    for (const other of this.ids()) void this.reload(other);
  }

  /** 이 페이지의 편집. 열려 있거나 보내지 못한 글이 남았을 때만 */
  editorOf(id: string): Editor | null {
    return this.#kept.get(id) ?? null;
  }

  /** 페이지를 지운다. 지우지 못하면 ApiError */
  async destroy(id: string): Promise<void> {
    await this.#kept.get(id)?.flush();
    await api(`/api/pages/${id}`, { method: 'DELETE' });
    this.drop(id);
    void library.load();
  }

  /** 지워진 페이지의 편집을 버린다 */
  drop(id: string): void {
    if (this.id === id) {
      this.#seq += 1;
      this.id = null;
      this.editor = null;
      this.state = 'idle';
    }
    this.#forget(id);
  }

  get dirty(): boolean {
    return [...this.#kept.values()].some((e) => e.dirty);
  }

  /** 모두 저장했으면 true */
  async flush(): Promise<boolean> {
    const done = await Promise.all([...this.#kept.values()].map((e) => e.flush()));
    return done.every(Boolean);
  }

  resume(): void {
    for (const e of this.#kept.values()) e.resume();
  }

  hide(): void {
    for (const e of this.#kept.values()) e.hide();
  }

  clear(): void {
    this.#seq += 1;
    for (const id of [...this.#kept.keys(), ...this.#recent.keys()]) this.#forget(id);
    this.id = null;
    this.editor = null;
    this.#broken = null;
    this.state = 'idle';
  }
}

export const pages = new Pages();
