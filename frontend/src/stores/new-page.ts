import { tick } from 'svelte';
import { ApiError } from '../lib/api';
import { newId } from '../lib/blocks';
import type { PageName } from '../lib/page';
import { randomEmoji } from '../icons/emoji';
import { pages } from './pages.svelte';
import { router } from './route.svelte';
import { toast } from './toast.svelte';

let creating = false;

/** 홈에서는 맨 위의 끝에 만들어 그리로 가고, 페이지 안에서는 맨 아래에 하위 페이지를 만들어 커서를 둔다 */
export async function newPage(): Promise<void> {
  const view = router.current;
  const editor = view.name === 'page' ? pages.editor : null;
  if (editor && editor.id === (view.name === 'page' ? view.id : '')) {
    const name: PageName = { id: newId('p'), title: '', icon: randomEmoji() };
    const to = editor.appendChild(name);
    if (editor.goto) editor.goto(to);
    else {
      await tick();
      const el = document.querySelector<HTMLElement>(`[data-block="${to.id}"]`);
      el?.scrollIntoView({ block: 'nearest' });
      el?.querySelector<HTMLElement>('a')?.focus({ preventScroll: true });
    }
    return;
  }
  await createPage();
}

/** 새 페이지를 만들어 그리로 간다. parent 가 없으면 맨 위의 끝 */
export async function createPage(parent?: string): Promise<void> {
  if (creating) return;
  creating = true;
  try {
    router.go({ name: 'page', id: (await pages.create(parent)).id });
  } catch (e) {
    toast.show(e instanceof ApiError ? e.message : '페이지를 만들지 못했어요.');
  } finally {
    creating = false;
  }
}
