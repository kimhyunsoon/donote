import { isImage, type FileMeta } from '../lib/files';
import { own, piecesOf, type Block, type Page, type Piece } from '../lib/page';
import { pages } from './pages.svelte';

export interface Photo {
  /** 블럭과 파일과 그 안에서 몇 번째인지. 자리를 옮겨도 같다 */
  key: string;
  file: string;
  meta: FileMeta;
}

function photosIn(b: Block, page: Page): Photo[] {
  const ids: string[] = [];
  const read = (list: readonly Piece[]): void => {
    for (const p of list) if (typeof p !== 'string' && 'file' in p) ids.push(p.file);
  };
  if (b.t === 'file') ids.push(b.file);
  else if (b.t === 'table') {
    const t = own(page.tables, b.table);
    for (const r of t?.rows ?? []) for (const c of t?.cols ?? []) if (c.t === 'content') read(piecesOf(own(r, c.id)));
  } else if ('c' in b) read(b.c);
  const seen = new Map<string, number>();
  return ids.flatMap((file) => {
    const meta = own(page.files, file);
    if (!meta || !isImage(meta)) return [];
    const n = seen.get(file) ?? 0;
    seen.set(file, n + 1);
    return [{ key: `${b.id}:${file}:${n}`, file, meta }];
  });
}

class Viewer {
  /** 보고 있는 사진. 닫혀 있으면 null */
  key = $state<string | null>(null);

  /** 열린 페이지의 사진. 화면에 보이는 순서다 */
  readonly photos = $derived.by((): Photo[] => {
    const e = pages.editor;
    if (!e) return [];
    return e.blocks.flatMap((b) => (e.conflicts.has(b.id) ? [] : photosIn(b, e.page)));
  });

  open(key: string): boolean {
    if (!this.photos.some((p) => p.key === key)) return false;
    this.key = key;
    return true;
  }

  /** 문서 안의 사진을 눌렀다. 문서의 사진이 아니면 false */
  from(el: HTMLElement): boolean {
    const row = el.closest<HTMLElement>('[data-block]');
    const file = el.dataset.file;
    if (!row || file === undefined) return false;
    const same = [...row.querySelectorAll<HTMLElement>('[data-file]')].filter((x) => x.dataset.file === file);
    return this.open(`${row.dataset.block}:${file}:${same.indexOf(el)}`);
  }

  close(): void {
    this.key = null;
  }
}

export const viewer = new Viewer();

/** 그냥 누르면 뷰어로 연다. 새 탭으로 열려던 것은 그대로 둔다 */
export function view(e: MouseEvent & { currentTarget: HTMLElement }): void {
  if (e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
  if (viewer.from(e.currentTarget)) e.preventDefault();
}
