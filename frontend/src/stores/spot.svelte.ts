import { tick } from 'svelte';
import { lit } from './lit.svelte';
import { pages } from './pages.svelte';
import { prefs } from './prefs.svelte';
import { router } from './route.svelte';

export interface Spot {
  block: string;
  row?: string;
  col?: string;
}

// 알림에서 찾아갈 곳. 페이지가 열리면 그 자리를 보인다
class Spots {
  #wanted: { page: string; spot: Spot; quiet: boolean; dy: number } | null = null;

  /** quiet 는 비추지 않고 그 자리를 화면 위에서 dy 만큼 더 내려 둔다. replace 는 지금 주소를 남기지 않는다 */
  go(page: string, spot: Spot | null, { quiet = false, replace = false, dy = 0 }: { quiet?: boolean; replace?: boolean; dy?: number } = {}): void {
    this.#wanted = spot ? { page, spot, quiet, dy } : null;
    if (pages.id === page && pages.editor) void this.show();
    else if (replace) router.replace({ name: 'page', id: page });
    else router.go({ name: 'page', id: page });
  }

  /** 주소는 옮기지 않고, 그 페이지가 열리면 비추지 않고 그 자리를 보인다 */
  expect(page: string, block: string, dy: number): void {
    this.#wanted = { page, spot: { block }, quiet: true, dy };
  }

  /** 열린 페이지에 찾아갈 곳이 있으면 보인다 */
  async show(): Promise<void> {
    const w = this.#wanted;
    if (!w || pages.editor?.id !== w.page) return;
    this.#wanted = null;
    const { block, row, col } = w.spot;
    prefs.reveal(pages.editor.blocks, block);
    await tick();
    const host = document.querySelector<HTMLElement>(`main [data-block="${block}"]`);
    const find = (selector: string): HTMLElement | null => host?.querySelector<HTMLElement>(selector) ?? null;
    const at = (row && (find(`[data-cell="${row} ${col}"]`) ?? find(`[data-row="${row}"]`))) || host;
    if (!at) return;
    if (w.quiet) {
      at.scrollIntoView({ block: 'start', inline: 'nearest' });
      at.closest('[data-scroll]')?.scrollBy({ top: Math.max(0, w.dy), behavior: 'instant' });
      return;
    }
    at.scrollIntoView({ block: 'center', inline: 'nearest' });
    // 걸러져 보이지 않는 행이면 표를 비춘다
    if (row && at !== host) lit.show([], [row]);
    else lit.show([block]);
  }
}

export const spots = new Spots();
