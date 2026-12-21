import { closeAll } from '../lib/modal';

// 주소(해시)는 두 틀이 함께 쓴다. 모든 주소는 두 틀에서 모두 그려진다
export type Route = { name: 'home' } | { name: 'page'; id: string } | { name: 'notice'; id: number } | { name: 'pensieve' } | { name: 'graph' } | { name: 'memory'; id: string } | { name: 'proposals' } | { name: 'proposal'; id: string } | { name: 'admin'; part: AdminPart };

/** 관리 화면에서 고르는 것 */
export type AdminPart = 'accounts' | 'teams' | 'company';

/** Pensieve 화면의 주소인지 */
export const inPensieve = (r: Route): boolean => r.name === 'pensieve' || r.name === 'graph' || r.name === 'memory' || r.name === 'proposals' || r.name === 'proposal' || r.name === 'admin';

export function parse(hash: string): Route {
  const body = hash.replace(/^#/, '');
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

/** 화면 위에 떠 있는 메뉴와 시트, 닫히며 남은 그림자 */
const LAYERS = '.pop, .trace, .overlay';
/** 이보다 오래 닫히고 있으면 기다리지 않고 옮겨 간다(ms) */
const WAIT = 1000;

/** 히스토리 칸에 붙이는 번호. 다시 켜도 앞의 것과 겹치지 않는다 */
let last = Date.now();

/** 화면을 옮기기 직전에 부른다. back 은 뒤로 가기나 앞으로 가기로 이미 지나온 칸에 온 것이다 */
export type Move = (from: number, to: number, back: boolean) => void;

class Router {
  current = $state<Route>({ name: 'home' });
  /** 마지막 이동이 뒤로 가기나 앞으로 가기로 지나온 칸에 온 것인지 */
  returning = false;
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
      this.returning = back;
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
    this.open(href(r));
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

  reset(): void {
    this.go({ name: 'home' });
  }
}

export const router = new Router();
