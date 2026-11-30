import { api } from '../lib/api';
import { cellOf, type Doc, type FileMeta, type Row, type TableDoc } from '../lib/doc';
import { uploadAll, type Uploaded } from '../lib/upload';
import { docs } from './docs.svelte';
import { edits } from './edits.svelte';
import { toast } from './toast.svelte';

const DONE = '파일을 붙였어요';

function uploading(): void {
  toast.show('파일을 올리는 중이에요', 60_000);
}

/** 올린 파일을 표의 칸에 더한다. 올리는 동안 바뀐 값이 있으면 그 뒤에 더한다 */
export function addToCell(table: TableDoc, rowId: string, key: string, list: Uploaded[]): void {
  if (list.length === 0) return;
  const open = docs.doc;
  const now = open?.path === table.path && open.kind === 'table' ? open : table;
  const row: Row | undefined = now.data?.rows.find((r) => r.id === rowId);
  const value = row && cellOf(row, key);
  const files: Record<string, FileMeta> = {};
  for (const { id, ...meta } of list) files[id] = meta;
  edits.cell(now, rowId, key, [...(Array.isArray(value) ? value : []), ...list.map((f) => `file:${f.id}`)], files);
}

export async function uploadToCell(table: TableDoc, rowId: string, key: string, files: File[]): Promise<void> {
  if (files.length === 0) return;
  uploading();
  const list = await uploadAll(files);
  if (list.length === files.length) toast.show(DONE);
  addToCell(table, rowId, key, list);
}

/** 마크다운의 줄 뒤에 올려 붙인다. line 이 null 이면 문서 끝 */
export async function uploadToDoc(doc: Doc, line: number | null, files: File[]): Promise<void> {
  if (files.length === 0) return;
  const held = edits.hold(doc, line);
  uploading();
  const list = await uploadAll(files);
  if (list.length === 0) return edits.release(held);
  const ok = await edits.attach(held, list.map((f) => f.id));
  if (ok && list.length === files.length) toast.show(DONE);
}

/** 이미 올린 파일을 문서 끝에 붙인다. 열려 있지 않은 문서도 된다 */
export async function addToEnd(path: string, list: Uploaded[]): Promise<void> {
  if (list.length === 0) return;
  try {
    const doc = docs.doc?.path === path ? docs.doc : await api<Doc>(`/api/docs?path=${encodeURIComponent(path)}`);
    if (await edits.attach(edits.hold(doc, null), list.map((f) => f.id))) toast.show(DONE);
  } catch {
    toast.show('파일을 붙이지 못했어요');
  }
}
