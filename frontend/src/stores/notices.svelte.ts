import { ApiError, api } from '../lib/api';
import { push } from './push.svelte';
import { spots, type Spot } from './spot.svelte';
import { toast } from './toast.svelte';

export interface Notice {
  id: number;
  type: 'mention' | 'remind';
  /** 부른 사람. 리마인더에는 없다 */
  by: string | null;
  /** 지워진 페이지면 null */
  page: string | null;
  title: string;
  /** 지워진 자리면 null */
  spot: Spot | null;
  text: string;
  at: string;
  read: boolean;
}

const SHOWN = 9000;

export function textOf(n: Notice): string {
  if (n.text !== '') return n.text;
  return n.type === 'remind' ? '리마인더' : '멘션';
}

class Notices {
  list = $state.raw<Notice[]>([]);
  unread = $state(0);
  /** 화면에 알린 마지막 것 */
  #top: number | null = null;
  #seq = 0;
  #told: typeof toast.current = null;

  /** 놓친 것을 읽는다. fresh 면 새로 온 것을 화면에 띄운다 */
  async load(fresh = false): Promise<void> {
    const seq = ++this.#seq;
    try {
      const got = await api<{ notices: Notice[]; unread: number }>('/api/notices');
      if (seq !== this.#seq) return;
      const top = this.#top;
      this.list = got.notices;
      this.#count(got.unread);
      this.#top = Math.max(top ?? 0, got.notices[0]?.id ?? 0);
      if (!fresh || top === null || document.visibilityState !== 'visible') return;
      const come = got.notices.filter((n) => n.id > top && !n.read);
      for (const n of come) push.seen(n.id);
      const last = come[0];
      if (last) this.#tell(last, come.length);
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
    }
  }

  #tell(n: Notice, count: number): void {
    const more = count > 1 ? ` 외 ${count - 1}개` : '';
    const who = n.type === 'remind' ? '리마인더' : `${n.by ?? ''} 님의 멘션`.trim();
    toast.show(`${who}: ${textOf(n)}${more}`, SHOWN, { label: '열기', run: () => void this.open(n.id) });
    this.#told = toast.current;
  }

  #count(n: number): void {
    this.unread = n;
    const nav = navigator as Navigator & { setAppBadge?: (n: number) => Promise<void>; clearAppBadge?: () => Promise<void> };
    void (n > 0 ? nav.setAppBadge?.(n) : nav.clearAppBadge?.())?.catch(() => undefined);
  }

  /** 그사이 옮기거나 지웠을 수 있어 지금의 자리를 묻는다. 없는 알림이면 false */
  async open(id: number): Promise<boolean> {
    try {
      this.#go((await api<{ notice: Notice }>(`/api/notices/${id}`)).notice);
      return true;
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      return false;
    }
  }

  #go(n: Notice): void {
    void this.read(n.id);
    if (n.page === null) toast.show('지워진 페이지예요.');
    else {
      spots.go(n.page, n.spot);
      if (n.spot === null) toast.show('알림이 온 자리는 지워졌어요.');
    }
  }

  /** 목록을 열었다 */
  show(): void {
    this.#hide();
    void this.load();
  }

  #hide(): void {
    if (this.#told !== null && toast.current === this.#told) toast.hide();
    this.#told = null;
  }

  async read(id?: number): Promise<void> {
    this.#hide();
    this.#seq += 1;
    this.list = this.list.map((n) => (id === undefined || n.id === id ? { ...n, read: true } : n));
    this.#count(this.list.filter((n) => !n.read).length);
    try {
      const path = id === undefined ? '/api/notices/read' : `/api/notices/${id}/read`;
      this.#count((await api<{ unread: number }>(path, { method: 'POST' })).unread);
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
    }
  }

  clear(): void {
    this.#seq += 1;
    this.#top = null;
    this.list = [];
    this.#count(0);
  }
}

export const notices = new Notices();
