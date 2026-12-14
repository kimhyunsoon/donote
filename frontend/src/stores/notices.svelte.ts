import { ApiError, api } from '../lib/api';
import { desktop, desktopMain } from '../lib/desktop';
import { load as loadStored, save as saveStored } from '../lib/storage';
import { push } from './push.svelte';
import { router } from './route.svelte';
import { session } from './session.svelte';
import { spots, type Spot } from './spot.svelte';
import { toast } from './toast.svelte';

export interface Notice {
  id: number;
  /** pensieve 는 전체 기억 제안의 알림이다 */
  type: 'mention' | 'remind' | 'pensieve';
  /** 부른 사람. 리마인더에는 없다. 제안 알림은 제안하거나 정한 계정 */
  by: string | null;
  /** 지워진 페이지면 null */
  page: string | null;
  title: string;
  /** 지워진 자리면 null */
  spot: Spot | null;
  text: string;
  at: string;
  read: boolean;
  /** 제안 알림이 여는 화면 주소 */
  open?: string;
}

const SHOWN = 9000;

export function textOf(n: Notice): string {
  if (n.text !== '') return n.text;
  return n.type === 'remind' ? '리마인더' : n.type === 'pensieve' ? n.title : '멘션';
}

function whoOf(n: Notice): string {
  if (n.type === 'remind') return '리마인더';
  if (n.type === 'pensieve') return n.title;
  return `${n.by ?? ''} 님의 멘션`.trim();
}

/** 데스크톱 앱이 마지막으로 앱에 넘긴 알림. 앱을 끈 동안 온 것을 켤 때 알리려고 남긴다 */
const toldKey = (): string => `donote.desktop.told.${session.id}`;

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
      if (desktopMain()) return await this.#desktop(got.notices, top, fresh);
      if (!fresh || top === null || document.visibilityState !== 'visible') return;
      const come = got.notices.filter((n) => n.id > top && !n.read);
      for (const n of come) push.seen(n.id);
      const last = come[0];
      if (last) this.#tell(last, come.length);
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
    }
  }

  /**
   * 데스크톱 앱. 창이 앞에 있으면 화면에 띄우고 다른 기기의 푸시를 막는다. 아니면 윈도우 알림으로 띄운다.
   * 처음 읽을 때는 앱을 끈 동안 온 것을 하나로 묶어 알린다
   */
  async #desktop(list: Notice[], top: number | null, fresh: boolean): Promise<void> {
    const newest = list[0]?.id ?? 0;
    const stored = loadStored<number | null>(toldKey(), null);
    // 다음 읽기가 같은 알림을 다시 넘기지 않게 기다리기 전에 적는다
    saveStored(toldKey(), Math.max(newest, stored ?? 0));
    let since: number;
    if (top !== null) {
      if (!fresh) return;
      since = top;
    } else {
      // 처음 설치해 남긴 것이 없으면 알리지 않는다
      if (typeof stored !== 'number') return;
      since = stored;
    }
    const come = list.filter((n) => n.id > since && !n.read);
    const last = come[0];
    if (!last) return;
    const front = await desktop.front();
    if (front === undefined) {
      if (top !== null) this.#tell(last, come.length);
      return;
    }
    if (front) {
      for (const n of come) push.seenEverywhere(n.id);
      this.#tell(last, come.length);
    } else if (!push.desktopOn) return;
    else if (come.length === 1) void desktop.notify(last.id, whoOf(last), textOf(last));
    else void desktop.notify(null, `안 읽은 알림 ${come.length}개`, `${whoOf(last)}: ${textOf(last)}`);
  }

  #tell(n: Notice, count: number): void {
    const more = count > 1 ? ` 외 ${count - 1}개` : '';
    toast.show(`${whoOf(n)}: ${textOf(n)}${more}`, SHOWN, { label: '열기', run: () => void this.open(n.id) });
    this.#told = toast.current;
  }

  #count(n: number): void {
    this.unread = n;
    if (desktopMain()) {
      void desktop.badge(n);
      return;
    }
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
    if (n.open) router.open(n.open);
    else if (n.page === null) toast.show('알림이 온 페이지가 지워졌어요.');
    else {
      spots.go(n.page, n.spot);
      if (n.spot === null) toast.show('알림이 온 블럭이 지워졌어요.');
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
