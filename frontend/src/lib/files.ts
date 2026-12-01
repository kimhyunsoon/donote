export interface FileMeta {
  name: string;
  mime: string;
  size: number;
}

/** 화면에서 바로 보여 주는 이미지 */
export function isImage(f: FileMeta): boolean {
  return /^image\/(jpeg|png|webp|gif)$/.test(f.mime);
}

/** 새 창에서 여는 종류. 나머지는 내려받는다 */
export function opensInline(f: FileMeta): boolean {
  return isImage(f) || f.mime === 'application/pdf';
}

export function fileUrl(id: string): string {
  return `/api/files/${encodeURIComponent(id)}`;
}

export function sizeLabel(bytes: number): string {
  if (bytes < 1024) return `${bytes}B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)}KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)}MB`;
}
