import type { Crumb } from '../ui/Breadcrumb.svelte';
import { copyText } from '../lib/code.svelte';
import { iconOf, siblings, titleOf, type PageName } from '../lib/page';
import { library } from '../stores/library.svelte';
import { pages } from '../stores/pages.svelte';
import { href, type Route } from '../stores/route.svelte';
import { toast } from '../stores/toast.svelte';

function crumb(p: PageName): Crumb {
  return { label: titleOf(p), emoji: iconOf(p) };
}

/** 맨 위에서 지금 보는 곳까지 */
export function crumbsOf(view: Route): Crumb[] {
  if (view.name !== 'page') return [];
  const open = pages.page?.id === view.id ? pages.page : null;
  const list: PageName[] = open ? [...open.path, open] : library.trail(view.id);
  return list.map((p, i) => (i < list.length - 1 ? { ...crumb(p), href: href({ name: 'page', id: p.id }) } : crumb(p)));
}

/** 지금 페이지와 같은 부모 아래의 페이지 */
export function siblingsOf(view: Route): (Crumb & { id: string; on: boolean })[] {
  if (view.name !== 'page') return [];
  return siblings(library.tree.nodes, view.id)
    .filter((n) => !n.broken)
    .map((n) => ({ ...crumb(n), id: n.id, href: href({ name: 'page', id: n.id }), on: n.id === view.id }));
}

/** 맨 위부터 이 페이지까지의 제목과 페이지 id. AI 에게 페이지를 알려 줄 때 붙여 넣는다 */
export function pathOf(id: string): string {
  const open = pages.page?.id === id ? pages.page : null;
  const list: PageName[] = open ? [...open.path, open] : library.trail(id);
  return `${list.map(titleOf).join(' / ')} (${id})`;
}

export async function copyPath(id: string): Promise<void> {
  if (await copyText(pathOf(id))) toast.show('경로를 복사했어요.');
}
