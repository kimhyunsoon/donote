import type { Crumb } from '../ui/Breadcrumb.svelte';
import { labelOf } from '../lib/tree';
import { library } from '../stores/library.svelte';
import { href, type Route } from '../stores/route.svelte';

/** 홈에서 지금 보는 곳까지 */
export function crumbsOf(view: Route): Crumb[] {
  const home: Crumb = { label: '홈', href: href({ name: 'home' }) };
  if (view.name === 'home') return [{ label: '홈' }];
  if (view.name === 'settings') return [home, { label: '설정' }];
  const parts = view.path.split('/').filter(Boolean);
  const up = parts.slice(0, -1).map((label, i) => ({ label, href: href({ name: 'folder', path: `/${parts.slice(0, i + 1).join('/')}` }) }));
  const node = library.find(view.path);
  return [home, ...up, { label: node ? labelOf(node) : (parts.at(-1) ?? '') }];
}
