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

/** 히스토리 칸에 붙이는 번호. 다시 켜도 앞의 것과 겹치지 않는다 */
let last = Date.now();

/** 화면을 옮기기 직전에 부른다. back 은 뒤로 가기나 앞으로 가기로 이미 지나온 칸에 온 것이다 */
export type Move = (from: number, to: number, back: boolean) => void;

class Router {
  current = $state<Route>({ name: 'home' });
  /** 지금 히스토리 칸의 번호 */
  #entry = 0;
  #moves: Move[] = [];

  constructor() {
    this.#mark();
    this.current = parse(location.hash);
    window.addEventListener('hashchange', () => {
      const from = this.#entry;
      const back = this.#mark();
      for (const move of this.#moves) move(from, this.#entry, back);
      this.current = parse(location.hash);
    });
  }

  /** 지금 칸의 번호를 읽고, 처음 온 칸이면 번호를 붙인다. 지나온 칸이면 참 */
  #mark(): boolean {
    const at: unknown = history.state?.entry;
    if (typeof at === 'number') {
      this.#entry = at;
      return true;
    }
    last = Math.max(Date.now(), last + 1);
    this.#entry = last;
    history.replaceState({ ...history.state, entry: last }, '');
    return false;
  }

  /** 화면을 옮기기 직전마다 부르게 한다. 옛 화면이 아직 그려져 있다 */
  onmove(move: Move): void {
    this.#moves.push(move);
  }

  go(r: Route): void {
    location.hash = href(r);
  }

  /** 지금 주소를 남기지 않고 옮긴다 */
  replace(r: Route): void {
    location.replace(href(r));
  }

  reset(): void {
    this.go({ name: 'home' });
  }
}

export const router = new Router();
