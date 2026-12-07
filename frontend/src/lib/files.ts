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

// 설치 앱에서 받은 파일을 여는 화면에는 앱으로 돌아올 길이 없다. 그래서 설치 앱은 파일을 공유 시트로 넘긴다.
// 공유 시트는 누른 직후에만 열 수 있어 받기를 누르기 전에 파일을 미리 읽어 둔다

/** 미리 읽은 파일. 오래된 것부터 버린다 */
const kept = new Map<string, File>();
const reading = new Set<string>();
const KEEP = 6;

function installed(): boolean {
  return matchMedia('(display-mode: standalone)').matches || (navigator as Navigator & { standalone?: boolean }).standalone === true;
}

/** 받기를 누를 수 있게 되면 부른다. 설치 앱이 아니면 아무것도 하지 않는다 */
export function prepare(id: string, name: string): void {
  if (!installed() || typeof navigator.canShare !== 'function' || kept.has(id) || reading.has(id)) return;
  reading.add(id);
  void fetch(fileUrl(id))
    .then((r) => (r.ok ? r.blob() : null))
    .then((b) => {
      if (!b) return;
      kept.set(id, new File([b], name, { type: b.type }));
      for (const old of [...kept.keys()].slice(0, -KEEP)) kept.delete(old);
    })
    .catch(() => undefined)
    .finally(() => reading.delete(id));
}

/** 미리 읽어 둔 파일이 있으면 공유 시트로 넘기고 true */
function share(id: string): boolean {
  const file = kept.get(id);
  if (!file || !navigator.canShare?.({ files: [file] })) return false;
  // 고르지 않고 닫아도 거절로 끝난다
  navigator.share({ files: [file] }).catch(() => undefined);
  return true;
}

/** 받기 링크를 눌렀다. 공유 시트로 넘겼으면 링크로 받지 않는다 */
export function saveClick(e: MouseEvent, id: string): void {
  if (share(id)) e.preventDefault();
}

export function saveFile(id: string, name: string): void {
  if (share(id)) return;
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
