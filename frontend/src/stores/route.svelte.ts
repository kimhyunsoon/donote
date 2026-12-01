// 주소(해시)는 두 틀이 함께 쓴다. 모든 주소는 두 틀에서 모두 그려진다
export type Route =
  | { name: 'home' }
  | { name: 'folder'; path: string }
  | { name: 'doc'; path: string }
  | { name: 'settings' };

function encodePath(path: string): string {
  return path.split('/').map(encodeURIComponent).join('/');
}

function decodePath(raw: string): string | null {
  try {
    return raw.split('/').map(decodeURIComponent).join('/').normalize('NFC');
  } catch {
    return null;
  }
}

export function parse(hash: string): Route {
  const body = hash.replace(/^#/, '');
  for (const name of ['doc', 'folder'] as const) {
    if (body.startsWith(`/${name}/`)) {
      const path = decodePath(body.slice(name.length + 1));
      return path === null || path === '/' ? { name: 'home' } : { name, path };
    }
  }
  if (body === '/settings') return { name: 'settings' };
  return { name: 'home' };
}

export function href(r: Route): string {
  if (r.name === 'home') return '#/';
  if (r.name === 'doc' || r.name === 'folder') return `#/${r.name}${encodePath(r.path)}`;
  return `#/${r.name}`;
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
