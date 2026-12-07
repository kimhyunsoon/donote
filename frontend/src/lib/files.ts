import { toast } from '../stores/toast.svelte';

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
const reading = new Map<string, Promise<File | null>>();
const KEEP = 6;

function installed(): boolean {
  return matchMedia('(display-mode: standalone)').matches || (navigator as Navigator & { standalone?: boolean }).standalone === true;
}

function load(id: string, name: string): Promise<File | null> {
  const got = kept.get(id);
  if (got) return Promise.resolve(got);
  const now = reading.get(id);
  if (now) return now;
  const next = fetch(fileUrl(id))
    .then((r) => (r.ok ? r.blob() : null))
    .then((b) => {
      if (!b) return null;
      const file = new File([b], name, { type: b.type });
      kept.set(id, file);
      for (const old of [...kept.keys()].slice(0, -KEEP)) kept.delete(old);
      return file;
    })
    .catch(() => null)
    .finally(() => reading.delete(id));
  reading.set(id, next);
  return next;
}

/** 받기를 누를 수 있게 되면 부른다. 설치 앱이 아니면 아무것도 하지 않는다 */
export function prepare(id: string, name: string): void {
  if (installed() && typeof navigator.canShare === 'function') void load(id, name);
}

/** 설치 앱의 받기. 어떤 경우에도 받은 파일을 여는 화면으로 가지 않는다 */
async function share(id: string, name: string): Promise<void> {
  if (typeof navigator.canShare !== 'function') {
    toast.show('이 기기에서는 파일을 받을 수 없어요.');
    return;
  }
  const file = await load(id, name);
  if (!file || !navigator.canShare({ files: [file] })) {
    toast.show('파일을 받지 못했어요.');
    return;
  }
  try {
    await navigator.share({ files: [file] });
  } catch (e) {
    // 읽는 사이 누른 때가 지나 거절되면 다시 누를 때는 읽어 둔 것으로 바로 열린다. 고르지 않고 닫은 것은 그대로 둔다
    if (e instanceof DOMException && e.name === 'NotAllowedError') toast.show('한 번 더 눌러 주세요.');
  }
}

/** 받기 링크를 눌렀다. 설치 앱은 링크로 받지 않고 공유 시트로 넘긴다 */
export function saveClick(e: MouseEvent, id: string, name: string): void {
  if (!installed()) return;
  e.preventDefault();
  void share(id, name);
}

export function saveFile(id: string, name: string): void {
  if (installed()) {
    void share(id, name);
    return;
  }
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
