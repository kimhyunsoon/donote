import { ApiError, api } from '../lib/api';
import { isBlank } from '../lib/blocks';
import { titleOf, type Page, type PageName, type PageNode } from '../lib/page';
import { confirm } from './confirm.svelte';
import { library } from './library.svelte';
import { pages } from './pages.svelte';
import { router } from './route.svelte';
import { toast } from './toast.svelte';

const UNSAVED = '아직 저장하지 못한 글이 있어요. 저장한 뒤 다시 해 주세요.';

// 트리와 홈과 페이지 메뉴가 함께 쓰는 페이지 단위의 일
class PageActions {
  /** 지우려는 페이지를 참조하는 페이지. 있으면 창으로 보인다 */
  referenced = $state.raw<PageName[] | null>(null);

  node(id: string): PageNode | undefined {
    return library.trail(id).at(-1);
  }

  /** 이 탭이 바꾼 것은 소켓이 알려 주지 않아 직접 다시 읽는다 */
  async #settle(): Promise<void> {
    await library.load();
    await Promise.all(pages.ids().map((id) => pages.reload(id)));
  }

  failed(e: unknown): void {
    if (!(e instanceof ApiError)) throw e;
    if (e.code === 'referenced') this.referenced = (e.body.pages as PageName[] | undefined) ?? [];
    else toast.show(e.status === 409 ? '그사이 바뀌었어요. 다시 해 주세요.' : e.message);
  }

  /** 페이지의 자리를 바꾼다. parent 가 null 이면 맨 위. after 는 같은 부모 아래의 페이지이고 null 이면 맨 앞, 없으면 맨 끝 */
  async move(id: string, parent: string | null, after?: string | null): Promise<boolean> {
    if (!(await pages.flush())) {
      toast.show(UNSAVED);
      return false;
    }
    const body = after === undefined ? { parent } : { parent, after };
    try {
      await api(`/api/pages/${id}/place`, { method: 'POST', body: JSON.stringify(body) });
      return true;
    } catch (e) {
      this.failed(e);
      return false;
    } finally {
      await this.#settle();
    }
  }

  async rename(id: string, title: string): Promise<void> {
    const e = pages.editorOf(id);
    if (e) {
      e.setTitle(title);
      await e.flush();
      await this.#settle();
    } else await this.#head(id, { title });
  }

  async setIcon(id: string, icon: string): Promise<void> {
    const e = pages.editorOf(id);
    if (e) {
      e.setIcon(icon);
      await e.flush();
      await this.#settle();
    } else await this.#head(id, { icon });
  }

  async #head(id: string, change: { title?: string; icon?: string }): Promise<void> {
    const rev = this.node(id)?.head;
    if (!rev) return;
    try {
      await api(`/api/pages/${id}/ops`, { method: 'POST', body: JSON.stringify({ ops: [{ op: 'head', rev, ...change }] }) });
    } catch (e) {
      this.failed(e);
    }
    await this.#settle();
  }

  /** 안쪽 페이지의 수 */
  inside(id: string): number {
    const count = (list: readonly PageNode[]): number => list.reduce((n, p) => n + 1 + count(p.children), 0);
    return count(this.node(id)?.children ?? []);
  }

  /** 이름도 내용도 안쪽 페이지도 없는 페이지는 묻지 않는다 */
  async ask(id: string, name: string): Promise<boolean> {
    const n = this.inside(id);
    if (n === 0 && (await this.#empty(id))) return true;
    const detail = n > 0 ? `${name} 과 안쪽 페이지 ${n}개가 함께 지워져요.` : `${name} 의 내용이 모두 지워져요.`;
    return confirm.ask({ title: '이 페이지를 지울까요?', detail, action: '지우기', danger: true });
  }

  async #empty(id: string): Promise<boolean> {
    const e = pages.editorOf(id);
    try {
      const page = e ? { title: e.title, blocks: e.blocks } : await api<Page>(`/api/pages/${encodeURIComponent(id)}`);
      return page.title.trim() === '' && page.blocks !== null && page.blocks.every((b) => isBlank(b));
    } catch {
      return false;
    }
  }

  /** 묻고 지운다. 보던 페이지가 함께 지워지면 그 위로 간다 */
  async remove(id: string): Promise<boolean> {
    const path = library.trail(id);
    const name = titleOf(path.at(-1) ?? pages.page ?? { title: '' });
    if (!(await this.ask(id, name))) return false;
    const view = router.current;
    const inside = view.name === 'page' && (view.id === id || library.trail(view.id).some((p) => p.id === id));
    try {
      await pages.destroy(id);
    } catch (e) {
      this.failed(e);
      return false;
    }
    if (inside) {
      const up = path.at(-2) ?? (pages.page?.id === id ? pages.page.path.at(-1) : undefined);
      router.go(up ? { name: 'page', id: up.id } : { name: 'home' });
    }
    toast.show('페이지를 지웠어요.');
    await this.#settle();
    return true;
  }
}

export const pageActions = new PageActions();
