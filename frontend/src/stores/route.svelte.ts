import { closeAll } from '../lib/modal';

// 주소(해시)는 두 틀이 함께 쓴다. 모든 주소는 두 틀에서 모두 그려진다
export type Route = { name: 'home' } | { name: 'page'; id: string } | { name: 'notice'; id: number } | { name: 'pensieve' } | { name: 'graph' } | { name: 'memory'; id: string } | { name: 'proposals' } | { name: 'proposal'; id: string } | { name: 'admin'; part: AdminPart };

/** 관리 화면에서 고르는 것 */
export type AdminPart = 'accounts' | 'teams' | 'company';

/** Pensieve 화면의 주소인지 */
export const inPensieve = (r: Route): boolean => r.name === 'pensieve' || r.name === 'graph' || r.name === 'memory' || r.name === 'proposals' || r.name === 'proposal' || r.name === 'admin';

/** 주소의 ? 뒤에 붙는 화면의 상태(찾는 낱말, 거르기, 펼친 것) */
export type Query = Readonly<Record<string, string>>;

/** 해시를 화면의 길과 상태로 나눈다 */
function split(hash: string): [path: string, query: string] {
  const at = hash.indexOf('?');
  return at < 0 ? [hash, ''] : [hash.slice(0, at), hash.slice(at + 1)];
}

const queryOf = (hash: string): Query => Object.fromEntries(new URLSearchParams(split(hash)[1]));

export function parse(hash: string): Route {
  const body = split(hash)[0].replace(/^#/, '');
  const page = /^\/page\/(p_[a-z0-9]+)$/.exec(body);
  if (page?.[1]) return { name: 'page', id: page[1] };
  const notice = /^\/notice\/(\d+)$/.exec(body);
  if (notice?.[1]) return { name: 'notice', id: Number(notice[1]) };
  if (body === '/pensieve') return { name: 'pensieve' };
  const memory = /^\/pensieve\/(m_[a-z0-9]+)$/.exec(body);
  if (memory?.[1]) return { name: 'memory', id: memory[1] };
  if (body === '/pensieve/graph') return { name: 'graph' };
  if (body === '/pensieve/proposals') return { name: 'proposals' };
  const proposal = /^\/pensieve\/proposals\/(p_[a-z0-9]+)$/.exec(body);
  if (proposal?.[1]) return { name: 'proposal', id: proposal[1] };
  const admin = /^\/pensieve\/admin(?:\/(accounts|teams|company))?$/.exec(body);
  if (admin) return { name: 'admin', part: (admin[1] ?? 'accounts') as AdminPart };
  return { name: 'home' };
}

export function href(r: Route): string {
  if (r.name === 'home') return '#/';
  if (r.name === 'notice') return `#/notice/${r.id}`;
  if (r.name === 'pensieve') return '#/pensieve';
  if (r.name === 'memory') return `#/pensieve/${r.id}`;
  if (r.name === 'graph') return '#/pensieve/graph';
  if (r.name === 'proposals') return '#/pensieve/proposals';
  if (r.name === 'proposal') return `#/pensieve/proposals/${r.id}`;
  if (r.name === 'admin') return `#/pensieve/admin/${r.part}`;
  return `#/page/${r.id}`;
}

/** 화면 위에 떠 있는 메뉴와 시트, 닫히며 남은 그림자. 관계도의 고른 기억 상자는 화면에 딸린 것이라 뺀다 */
const LAYERS = '.pop:not(.chosen), .trace, .overlay';
/** 이보다 오래 닫히고 있으면 기다리지 않고 옮겨 간다(ms) */
const WAIT = 1000;

/** 히스토리 칸에 붙이는 번호. 다시 켜도 앞의 것과 겹치지 않는다 */
let last = Date.now();

/** 화면을 옮기기 직전에 부른다. back 은 뒤로 가기나 앞으로 가기로 이미 지나온 칸에 온 것이고, stay 는 같은 화면에서 상태만 바꾼 것이다 */
export type Move = (from: number, to: number, back: boolean, stay: boolean) => void;

class Router {
  current = $state<Route>({ name: 'home' });
  /** 지금 화면의 상태. 바꿀 때는 set 으로 */
  query = $state.raw<Query>(queryOf(location.hash));
  /** 지금 화면의 길 */
  #path = split(location.hash)[0];
  /** 상태가 있는 화면을 마지막으로 본 주소 */
  #seen = new Map<string, string>();
  /** 마지막 이동이 뒤로 가기나 앞으로 가기로 지나온 칸에 온 것인지 */
  returning = false;
  /** 지금 히스토리 칸의 번호 */
  #entry = 0;
  #moves: Move[] = [];

  constructor() {
    this.#mark();
    this.current = parse(location.hash);
    this.#note();
    window.addEventListener('hashchange', () => {
      const from = this.#entry;
      const back = this.#mark();
      for (const move of this.#moves) move(from, this.#entry, back, false);
      this.returning = back;
      this.#path = split(location.hash)[0];
      this.current = parse(location.hash);
      this.query = queryOf(location.hash);
      this.#note();
    });
  }

  /** 지금 칸의 번호를 읽고, 처음 온 칸이면 번호를 붙인다. 지나온 칸이면 참 */
  #mark(): boolean {
    const at: unknown = history.state?.entry;
    if (typeof at === 'number') {
      this.#entry = at;
      return true;
    }
    this.#entry = this.#next();
    history.replaceState({ ...history.state, entry: this.#entry }, '');
    return false;
  }

  #next(): number {
    last = Math.max(Date.now(), last + 1);
    return last;
  }

  #note(): void {
    const path = href(this.current);
    if (Object.keys(this.query).length > 0) this.#seen.set(path, location.hash);
    else this.#seen.delete(path);
  }

  /** 화면을 옮기기 직전마다 부르게 한다. 옛 화면이 아직 그려져 있다 */
  onmove(move: Move): void {
    this.#moves.push(move);
  }

  /**
   * 지금 화면의 상태를 바꾼다. 빈 값은 주소에서 뺀다.
   * 뒤로 가기로 되돌릴 것은 칸을 새로 쌓고, 치는 낱말과 펼치기는 replace 로 지금 칸을 고친다
   */
  set(next: Readonly<Record<string, string | null>>, replace = false): void {
    // 다른 화면으로 옮겨 가는 중이면 그 주소를 덮지 않는다
    if (split(location.hash)[0] !== this.#path) return;
    const q = new URLSearchParams(this.query);
    for (const [k, v] of Object.entries(next)) {
      if (v) q.set(k, v);
      else q.delete(k);
    }
    const text = q.toString();
    if (text === new URLSearchParams(this.query).toString()) return;
    const hash = `${this.#path || '#/'}${text && `?${text}`}`;
    if (replace) history.replaceState(history.state, '', hash);
    else {
      const from = this.#entry;
      this.#entry = this.#next();
      for (const move of this.#moves) move(from, this.#entry, false, true);
      history.pushState({ entry: this.#entry }, '', hash);
    }
    this.#path = split(hash)[0];
    this.query = Object.fromEntries(q);
    this.#note();
  }

  /** 그 화면을 마지막으로 보던 상태까지 담은 주소 */
  seen(r: Route): string {
    return this.#seen.get(href(r)) ?? href(r);
  }

  /** 그 화면을 마지막으로 보던 상태로 연다 */
  go(r: Route): void {
    this.open(this.seen(r));
  }

  /** 열린 창과 메뉴가 있으면 닫고, 다 내려가 사라진 뒤에 옮겨 간다. iOS 는 떠나는 화면을 찍어 두었다가 뒤로 가기 스와이프 동안 보인다 */
  open(hash: string): void {
    closeAll();
    const started = performance.now();
    const go = (): void => {
      // 닫히는 것이 끝나지 않아도 오래 기다리지는 않는다
      if (document.querySelector(LAYERS) && performance.now() - started < WAIT) requestAnimationFrame(go);
      else location.hash = hash;
    };
    if (document.querySelector(LAYERS)) requestAnimationFrame(go);
    else location.hash = hash;
  }

  /** 지금 주소를 남기지 않고 옮긴다 */
  replace(r: Route): void {
    location.replace(href(r));
  }

  /** 보던 상태를 잊고 홈으로 간다 */
  reset(): void {
    this.#seen.clear();
    this.go({ name: 'home' });
  }
}

export const router = new Router();
