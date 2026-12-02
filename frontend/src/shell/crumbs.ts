import type { Crumb } from '../ui/Breadcrumb.svelte';
import { iconOf, siblings, titleOf, type PageName } from '../lib/page';
import { library } from '../stores/library.svelte';
import { pages } from '../stores/pages.svelte';
import { href, type Route } from '../stores/route.svelte';

function crumb(p: PageName): Crumb {
  const icon = iconOf(p);
  return icon === 'file' ? { label: titleOf(p) } : { label: titleOf(p), icon };
}

/** 맨 위에서 지금 보는 곳까지. home 이면 홈부터 */
export function crumbsOf(view: Route, home = false): Crumb[] {
  const start: Crumb[] = home ? [{ label: '홈', href: href({ name: 'home' }) }] : [];
  if (view.name !== 'page') return home ? [{ label: '홈' }] : [];
  const open = pages.page?.id === view.id ? pages.page : null;
  const list: PageName[] = open ? [...open.path, open] : library.trail(view.id);
  return [...start, ...list.map((p, i) => (i < list.length - 1 ? { ...crumb(p), href: href({ name: 'page', id: p.id }) } : crumb(p)))];
}

/** 지금 페이지와 같은 부모 아래의 페이지 */
export function siblingsOf(view: Route): (Crumb & { id: string; on: boolean })[] {
  if (view.name !== 'page') return [];
  return siblings(library.tree.nodes, view.id)
    .filter((n) => !n.broken)
    .map((n) => ({ ...crumb(n), id: n.id, href: href({ name: 'page', id: n.id }), on: n.id === view.id }));
}
