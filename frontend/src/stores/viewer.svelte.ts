import { isImage, type FileMeta } from '../lib/files';
import { own, piecesOf, type Block, type Page, type Piece } from '../lib/page';
import { shownRows } from '../lib/table-view';
import type { Tables } from './editor.svelte';
import { pages } from './pages.svelte';
import { tableLooks } from './table-looks.svelte';

export interface Photo {
  /** 블럭이나 칸, 파일, 그 안에서 몇 번째인지. 자리를 옮겨도 같다 */
  key: string;
  file: string;
  meta: FileMeta;
}

const filesIn = (list: readonly Piece[]): string[] => list.flatMap((p) => (typeof p !== 'string' && 'file' in p ? [p.file] : []));

function photosOf(place: string, ids: readonly string[], page: Page): Photo[] {
  const seen = new Map<string, number>();
  return ids.flatMap((file) => {
    const meta = own(page.files, file);
    if (!meta || !isImage(meta)) return [];
    const n = seen.get(file) ?? 0;
    seen.set(file, n + 1);
    return [{ key: `${place}:${file}:${n}`, file, meta }];
  });
}

function photosIn(b: Block, page: Page, tables: Tables): Photo[] {
  if (b.t === 'file') return photosOf(b.id, [b.file], page);
  if (b.t !== 'table') return 'c' in b ? photosOf(b.id, filesIn(b.c), page) : [];
  const t = own(tables, b.table);
  const rows = t ? shownRows(t, tableLooks.get(b.table), page) : [];
  return rows.flatMap((r) => (t?.cols ?? []).flatMap((c) => (c.t === 'content' ? photosOf(`${b.id} ${r.id} ${c.id}`, filesIn(piecesOf(own(r, c.id))), page) : [])));
}

class Viewer {
  /** 보고 있는 사진. 닫혀 있으면 null */
  key = $state<string | null>(null);

  /** 열린 페이지의 사진. 화면에 보이는 순서다 */
  readonly photos = $derived.by((): Photo[] => {
    const e = pages.editor;
    if (!e) return [];
    return e.blocks.flatMap((b) => (e.conflicts.has(b.id) ? [] : photosIn(b, e.page, e.tables)));
  });

  open(key: string): boolean {
    if (!this.photos.some((p) => p.key === key)) return false;
    this.key = key;
    return true;
  }

  /** 문서 안의 사진을 눌렀다. 문서의 사진이 아니면 false */
  from(el: HTMLElement): boolean {
    const row = el.closest<HTMLElement>('[data-block], [data-photos]');
    const block = row?.dataset.block ?? row?.dataset.photos;
    const file = el.dataset.file;
    if (!row || block === undefined || file === undefined) return false;
    const cell = el.closest<HTMLElement>('[data-cell]');
    const same = [...(cell ?? row).querySelectorAll<HTMLElement>('[data-file]')].filter((x) => x.dataset.file === file);
    const place = cell ? `${block} ${cell.dataset.cell}` : block;
    return this.open(`${place}:${file}:${same.indexOf(el)}`);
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
