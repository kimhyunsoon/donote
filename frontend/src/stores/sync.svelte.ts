import { library } from './library.svelte';
import { notices } from './notices.svelte';
import { pensieve } from './pensieve.svelte';
import { pages } from './pages.svelte';
import { router } from './route.svelte';
import { users } from './users.svelte';

/** 한꺼번에 온 알림은 모아서 한 번만 읽는다 */
const GATHER = 120;

/** 다른 곳에서 바뀐 페이지. 지워졌으면 rev 가 null */
export interface Notice {
  page: string;
  blocks: string[];
  rev: string | null;
  /** 페이지의 이름이나 자리가 바뀌었는지 */
  tree?: boolean;
}

class Sync {
  #pages = new Map<string, string | null>();
  /** 이름이나 자리가 바뀐 페이지 */
  #named = new Set<string>();
  #all = false;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #busy = false;

  notice(n: Notice): void {
    this.#pages.set(n.page, n.rev);
    if (n.tree) this.#named.add(n.page);
    this.#later();
  }

  /** 무엇이 바뀌었는지 모를 때 보던 것을 모두 다시 읽는다 */
  all(): void {
    this.#all = true;
    this.#later();
  }

  clear(): void {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#take();
  }

  #take(): { pages: Map<string, string | null>; named: Set<string>; all: boolean } {
    const got = { pages: this.#pages, named: this.#named, all: this.#all };
    this.#pages = new Map();
    this.#named = new Set();
    this.#all = false;
    return got;
  }

  #later(): void {
    if (this.#busy) return;
    this.#timer ??= setTimeout(() => void this.#run(), GATHER);
  }

  async #run(): Promise<void> {
    this.#timer = undefined;
    this.#busy = true;
    try {
      const { pages: changed, named, all } = this.#take();
      const jobs: Promise<unknown>[] = [];
      // 홈은 목록이 바뀌면 앞부분도 다시 읽는다
      if (all || named.size > 0 || router.current.name === 'home') jobs.push(library.load());
      if (all) {
        jobs.push(notices.load(true), users.load());
        pensieve.changed([]);
      }
      for (const id of pages.ids()) {
        if (all || [...named].some((n) => pages.mentions(id, n))) jobs.push(pages.reload(id));
        else if (changed.has(id)) jobs.push(pages.reload(id, changed.get(id)));
      }
      await Promise.all(jobs);
    } finally {
      this.#busy = false;
      // 읽는 동안 온 알림
      if (this.#all || this.#pages.size > 0) this.#later();
    }
  }
}

export const sync = new Sync();
