import type { Crumb } from '../ui/Breadcrumb.svelte';
import { iconOf, titleOf, type PageName } from '../lib/page';
import { library } from '../stores/library.svelte';
import { pages } from '../stores/pages.svelte';
import { href, type Route } from '../stores/route.svelte';

function crumb(p: PageName): Crumb {
  const icon = iconOf(p);
  return icon === 'file' ? { label: titleOf(p) } : { label: titleOf(p), icon };
}

/** 홈에서 지금 보는 곳까지 */
export function crumbsOf(view: Route): Crumb[] {
  const home: Crumb = { label: '홈', href: href({ name: 'home' }) };
  if (view.name === 'home' || view.name === 'notice') return [{ label: '홈' }];
  if (view.name === 'settings') return [home, { label: '설정' }];
  const open = pages.page?.id === view.id ? pages.page : null;
  const list: PageName[] = open ? [...open.path, open] : library.trail(view.id);
  return [home, ...list.map((p, i) => (i < list.length - 1 ? { ...crumb(p), href: href({ name: 'page', id: p.id }) } : crumb(p)))];
}
