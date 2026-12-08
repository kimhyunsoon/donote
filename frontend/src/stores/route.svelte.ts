// 주소(해시)는 두 틀이 함께 쓴다. 모든 주소는 두 틀에서 모두 그려진다
export type Route = { name: 'home' } | { name: 'page'; id: string } | { name: 'notice'; id: number };

export function parse(hash: string): Route {
  const body = hash.replace(/^#/, '');
  const page = /^\/page\/(p_[a-z0-9]+)$/.exec(body);
  if (page?.[1]) return { name: 'page', id: page[1] };
  const notice = /^\/notice\/(\d+)$/.exec(body);
  if (notice?.[1]) return { name: 'notice', id: Number(notice[1]) };
  return { name: 'home' };
}

export function href(r: Route): string {
  if (r.name === 'home') return '#/';
  if (r.name === 'notice') return `#/notice/${r.id}`;
  return `#/page/${r.id}`;
}

/** 지나온 칸에 붙이는 번호 */
let last = 0;

/** 화면을 옮기기 직전에 부른다. back 은 뒤로 가기나 앞으로 가기로 이미 지나온 칸에 온 것이다 */
export type Move = (from: number, to: number, back: boolean) => void;

interface Step {
  entry: number;
  hash: string;
}

class Router {
  current = $state<Route>({ name: 'home' });
  /** 지나온 주소의 차례와 지금 자리. iOS 홈 화면 앱은 화면을 옮기며 히스토리를 고치면 문서를 다시 불러오므로, 히스토리는 건드리지 않고 따로 적는다 */
  #trail: Step[] = [{ entry: ++last, hash: location.hash }];
  #at = 0;
  /** 앱이 새로 옮겨 가는 중. 지나온 주소와 같아도 새 칸이다 */
  #fresh: 'push' | 'replace' | null = null;
  #moves: Move[] = [];

  constructor() {
    this.current = parse(location.hash);
    // 앱 안의 링크를 누른 것은 새로 옮겨 가는 것이다. 링크가 막혔으면 그 일을 맡은 곳이 open 으로 옮긴다
    window.addEventListener('click', (e) => {
      const link = e.target instanceof Element ? e.target.closest('a[href^="#"]') : null;
      if (link && !e.defaultPrevented) this.#mark(link.getAttribute('href') ?? '', 'push');
    });
    window.addEventListener('hashchange', () => {
      const from = this.#trail[this.#at]?.entry ?? 0;
      const back = this.#step(location.hash);
      for (const move of this.#moves) move(from, this.#trail[this.#at]?.entry ?? 0, back);
      this.current = parse(location.hash);
    });
  }

  /** 바뀐 주소로 자리를 옮긴다. 바로 앞이나 뒤의 칸과 같으면 그리로 돌아간 것으로 본다. 돌아갔으면 참 */
  #step(hash: string): boolean {
    const fresh = this.#fresh;
    this.#fresh = null;
    if (fresh === null && this.#trail[this.#at - 1]?.hash === hash) {
      this.#at -= 1;
      return true;
    }
    if (fresh === null && this.#trail[this.#at + 1]?.hash === hash) {
      this.#at += 1;
      return true;
    }
    const step = { entry: ++last, hash };
    if (fresh === 'replace') this.#trail[this.#at] = step;
    else {
      this.#trail = [...this.#trail.slice(0, this.#at + 1), step];
      this.#at += 1;
    }
    return false;
  }

  /** 화면을 옮기기 직전마다 부르게 한다. 옛 화면이 아직 그려져 있다 */
  onmove(move: Move): void {
    this.#moves.push(move);
  }

  go(r: Route): void {
    this.open(href(r));
  }

  /** 이 주소로 새로 옮겨 간다 */
  open(hash: string): void {
    this.#mark(hash, 'push');
    location.hash = hash;
  }

  #mark(hash: string, how: 'push' | 'replace'): void {
    if (location.hash !== hash) this.#fresh = how;
  }

  /** 지금 주소를 남기지 않고 옮긴다 */
  replace(r: Route): void {
    const to = href(r);
    this.#mark(to, 'replace');
    location.replace(to);
  }

  reset(): void {
    this.go({ name: 'home' });
  }
}

export const router = new Router();
