import { MAX_FILE } from './files';

/** 붙여 넣거나 끌어 놓은 것. 폴더는 이름만 있다 */
export interface Incoming {
  files: File[];
  folders: string[];
}

/** 이벤트 안에서 바로 읽어야 한다 */
export function incoming(dt: DataTransfer | null): Incoming {
  const out: Incoming = { files: [], folders: [] };
  for (const item of dt?.items ?? []) {
    if (item.kind !== 'file') continue;
    const entry = item.webkitGetAsEntry();
    if (entry?.isDirectory) {
      out.folders.push(entry.name);
      continue;
    }
    const f = item.getAsFile();
    if (f) out.files.push(f);
  }
  return out;
}

/** 글과 함께 온 파일은 글의 그림이다. 글이 파일 이름뿐이면 파일이다 */
export function isTextFirst(text: string, got: Incoming): boolean {
  const lines = text.split(/\r?\n/).map((l) => l.trim()).filter((l) => l !== '');
  if (lines.length === 0) return false;
  const names = new Set([...got.files.map((f) => f.name), ...got.folders].map((n) => n.normalize('NFC')));
  return !lines.every((l) => names.has((l.split(/[/\\]/).at(-1) ?? '').normalize('NFC')));
}

/** 올릴 수 있는 것과 올리지 못하는 까닭 */
export function sortOut(got: Incoming): { files: File[]; why: string } {
  const big = got.files.filter((f) => f.size > MAX_FILE);
  const empty = got.files.filter((f) => f.size === 0);
  const some = (list: readonly File[]): string => (list.length === 1 ? (list[0] as File).name : `파일 ${list.length}개`);
  const why = [
    big.length > 0 ? `${some(big)}: 20MB 까지 올릴 수 있어요.` : '',
    empty.length > 0 ? `${some(empty)}: 빈 파일은 올릴 수 없어요.` : '',
    got.folders.length > 0 ? '폴더는 올릴 수 없어요. 안의 파일을 골라 주세요.' : '',
  ].filter((w) => w !== '');
  return { files: got.files.filter((f) => f.size > 0 && f.size <= MAX_FILE), why: why.join('\n') };
}
