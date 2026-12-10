import { desktop, inDesktop } from '../lib/desktop';
import { pages } from './pages.svelte';

/** 데스크톱 앱이 알리는 받기 하나 */
interface Told {
  id: number | null;
  state: 'start' | 'progress' | 'done' | 'fail';
  name: string;
  /** 받은 주소의 경로. 시작할 때만 온다 */
  path?: string;
  /** 지금까지 받은 바이트 */
  bytes?: number;
  /** 받은 파일을 열 수 있다 */
  open?: boolean;
}

export interface Download {
  key: number;
  id: number | null;
  name: string;
  state: 'going' | 'done' | 'failed';
  bytes: number | null;
  /** 모르면 null */
  total: number | null;
  open: boolean;
}

/** 다 받은 카드는 이만큼 뒤에 닫힌다 */
const SHOWN = 15_000;

/** 열린 페이지에 그 파일이 있으면 크기를 안다 */
function totalOf(path: string | undefined): number | null {
  const file = path?.match(/^\/api\/files\/([^/?]+)/)?.[1];
  return (file && pages.editor?.page.files[file]?.size) || null;
}

// 데스크톱 앱에서 받는 파일. 브라우저는 제 받기 화면을 쓴다
class Downloads {
  list = $state<Download[]>([]);
  #key = 0;
  #timers = new Map<number, ReturnType<typeof setTimeout>>();

  #find(id: number | null): Download | undefined {
    return id === null ? undefined : this.list.find((d) => d.id === id);
  }

  told(t: Told): void {
    if (t.state === 'start') {
      this.list = [...this.list, { key: ++this.#key, id: t.id, name: t.name, state: 'going', bytes: null, total: totalOf(t.path), open: false }];
      return;
    }
    const d = this.#find(t.id);
    if (!d) {
      if (t.state !== 'progress') this.list = [...this.list, { key: ++this.#key, id: t.id, name: t.name, state: t.state === 'done' ? 'done' : 'failed', bytes: null, total: null, open: t.open === true }];
      return;
    }
    if (t.state === 'progress') {
      d.bytes = t.bytes ?? d.bytes;
      return;
    }
    d.name = t.name;
    d.state = t.state === 'done' ? 'done' : 'failed';
    d.open = t.open === true;
    if (d.state === 'done') this.#later(d);
  }

  #later(d: Download): void {
    this.#timers.set(d.key, setTimeout(() => this.dismiss(d.key), SHOWN));
  }

  /** 보고 있는 동안에는 닫지 않는다 */
  hold(on: boolean): void {
    for (const t of this.#timers.values()) clearTimeout(t);
    this.#timers.clear();
    if (!on) for (const d of this.list) if (d.state === 'done') this.#later(d);
  }

  dismiss(key: number): void {
    clearTimeout(this.#timers.get(key));
    this.#timers.delete(key);
    this.list = this.list.filter((d) => d.key !== key);
  }

  /** 열지 못하면 false */
  async open(d: Download, folder: boolean): Promise<boolean> {
    if (d.id === null) return false;
    const done = await (folder ? desktop.openFolder(d.id) : desktop.openFile(d.id));
    if (done === undefined) return false;
    this.dismiss(d.key);
    return true;
  }
}

export const downloads = new Downloads();

/** 데스크톱 앱이 받기의 시작, 진행, 끝을 알린다. 받았다고 답하지 않으면 앱이 탐색기를 연다 */
export function listenDownloads(): void {
  if (!inDesktop()) return;
  (window as Window & { __donoteDownload?: (t: Told) => boolean }).__donoteDownload = (t) => {
    downloads.told(t);
    return true;
  };
}
