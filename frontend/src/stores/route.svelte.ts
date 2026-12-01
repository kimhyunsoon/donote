// 주소(해시)는 두 틀이 함께 쓴다. 모든 주소는 두 틀에서 모두 그려진다
export type Route = { name: 'home' } | { name: 'page'; id: string } | { name: 'settings' };

export function parse(hash: string): Route {
  const body = hash.replace(/^#/, '');
  const page = /^\/page\/(p_[a-z0-9]+)$/.exec(body);
  if (page?.[1]) return { name: 'page', id: page[1] };
  if (body === '/settings') return { name: 'settings' };
  return { name: 'home' };
}

export function href(r: Route): string {
  if (r.name === 'home') return '#/';
  return r.name === 'page' ? `#/page/${r.id}` : '#/settings';
}

class Router {
  current = $state<Route>({ name: 'home' });

  constructor() {
    this.#read();
    window.addEventListener('hashchange', () => this.#read());
  }

  #read(): void {
    this.current = parse(location.hash);
  }

  go(r: Route): void {
    location.hash = href(r);
  }

  reset(): void {
    this.go({ name: 'home' });
  }
}

export const router = new Router();
