// 주소(해시)는 두 틀이 함께 쓴다. 모든 주소는 두 틀에서 모두 그려진다
export type Route =
  | { name: 'home' }
  | { name: 'folder'; path: string }
  | { name: 'doc'; path: string }
  | { name: 'calendar' }
  | { name: 'chat' }
  | { name: 'settings' };

export type DocsRoute = Extract<Route, { name: 'home' | 'folder' | 'doc' }>;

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
  if (body === '/calendar' || body === '/chat' || body === '/settings') {
    return { name: body.slice(1) as 'calendar' | 'chat' | 'settings' };
  }
  return { name: 'home' };
}

export function href(r: Route): string {
  if (r.name === 'home') return '#/';
  if (r.name === 'doc' || r.name === 'folder') return `#/${r.name}${encodePath(r.path)}`;
  return `#/${r.name}`;
}

/** 문서나 폴더가 들어 있는 곳 */
export function parentOf(path: string): DocsRoute {
  const i = path.lastIndexOf('/');
  return i > 0 ? { name: 'folder', path: path.slice(0, i) } : { name: 'home' };
}

function isDocs(r: Route): r is DocsRoute {
  return r.name === 'home' || r.name === 'folder' || r.name === 'doc';
}

class Router {
  current = $state<Route>({ name: 'home' });
  /** 마지막으로 보던 문서 쪽 주소. 다른 탭에 갔다 와도, 틀이 바뀌어도 이어진다 */
  docs = $state<DocsRoute>({ name: 'home' });

  constructor() {
    this.#read();
    window.addEventListener('hashchange', () => this.#read());
  }

  #read(): void {
    const r = parse(location.hash);
    this.current = r;
    if (isDocs(r)) this.docs = r;
  }

  go(r: Route): void {
    location.hash = href(r);
  }

  reset(): void {
    this.docs = { name: 'home' };
    this.go({ name: 'home' });
  }
}

export const router = new Router();
