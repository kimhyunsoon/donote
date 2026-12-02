export interface FileMeta {
  name: string;
  mime: string;
  size: number;
  /** 화면에 보이는 가로와 세로. 이미지가 아니거나 알 수 없으면 null */
  width?: number | null;
  height?: number | null;
}

export interface StoredFile extends FileMeta {
  id: string;
}

export const MAX_FILE = 20 * 1024 * 1024;
/** 썸네일의 너비. 저장할 수 있는 범위 안에 있다 */
export const MIN_THUMB = 48;
export const MAX_THUMB = 4000;
/** 세로로 긴 이미지는 처음에 이 높이까지 보인다 */
const TALL = 640;
const PAGE = 820;

/** 화면에서 바로 보여 주는 이미지 */
export function isImage(f: FileMeta): boolean {
  return /^image\/(jpeg|png|webp|gif)$/.test(f.mime);
}

/** 새 창에서 여는 종류. 나머지는 내려받는다 */
export function opensInline(f: FileMeta): boolean {
  return isImage(f) || f.mime === 'application/pdf';
}

let base = '/api/files/';

/** 공유 화면은 그 주소 아래에서 파일을 받는다 */
export function useFiles(at: string): void {
  base = at;
}

export function fileUrl(id: string): string {
  return `${base}${encodeURIComponent(id)}`;
}

/** 여는 종류라도 내려받는 주소 */
export function saveUrl(id: string): string {
  return `${fileUrl(id)}?save=1`;
}

/** 처음 보이는 너비. 정하지 않아도 되면 undefined */
export function thumbWidth(f: FileMeta): number | undefined {
  if (!f.width || !f.height) return undefined;
  const shown = (Math.min(f.width, PAGE) / f.width) * f.height;
  if (shown <= TALL) return undefined;
  return Math.min(MAX_THUMB, Math.max(MIN_THUMB, Math.round((TALL * f.width) / f.height)));
}

export function saveFile(id: string, name: string): void {
  const a = document.createElement('a');
  a.href = saveUrl(id);
  a.download = name;
  a.click();
}

export function sizeLabel(bytes: number): string {
  if (bytes < 1024) return `${bytes}B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)}KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)}MB`;
}
