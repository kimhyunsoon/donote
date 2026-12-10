import { isImage, thumbWidth, type FileMeta } from './files';
import type { Block, FileBlock, Piece, TextBlock } from './page';
import { indentOf, withIndent } from './outline';
import { lengthOf, oneLine, settled, textIn, textOf } from './pieces';

/** 글을 고칠 수 있는 블럭 */
export type Written = Extract<Block, { t: 'text' | 'heading' | 'check' | 'bullet' | 'number' | 'toggle' | 'remind' | 'code' }>;

/** 블럭의 종류와 종류에 딸린 값 */
export type Shape =
  | { t: 'text' | 'bullet' | 'number' | 'toggle' }
  | { t: 'heading'; level: 1 | 2 | 3 }
  | { t: 'check'; on: boolean }
  | { t: 'remind'; at: string; by?: number }
  | { t: 'code'; lang?: string };

const CHARS = '0123456789abcdefghijklmnopqrstuvwxyz';

export function newId(prefix: 'b' | 'p' | 'u' | 'r' | 'c' | 'k'): string {
  const bytes = crypto.getRandomValues(new Uint8Array(12));
  return `${prefix}_${Array.from(bytes, (b) => CHARS[b % 36]).join('')}`;
}

export function isWritten(b: Block | null | undefined): b is Written {
  return !!b && 'c' in b;
}

/** 다른 문서를 가진 블럭. 편집만으로는 지우지 않는다 */
export function ownsDocument(b: Block): boolean {
  return b.t === 'page' || b.t === 'table';
}

/** 줄바꿈을 저장할 수 있는 종류 */
export function allowsBreaks(t: Block['t']): boolean {
  return t === 'text' || t === 'bullet' || t === 'number' || t === 'toggle' || t === 'code';
}

export function isEmpty(b: Written): boolean {
  return lengthOf(b.c) === 0;
}

/** 그 자리에 다른 것을 놓아도 잃는 것이 없는 블럭 */
export function isBlank(b: Block | null | undefined): boolean {
  return isWritten(b) && b.t !== 'remind' && b.t !== 'code' && isEmpty(b);
}

export function blank(shape: Shape = { t: 'text' }, c: TextBlock['c'] = [], indent = 0): Written {
  return withIndent({ id: newId('b'), rev: '', ...shape, c } as Written, indent);
}

/** 코드에 넣을 글. 글자가 아닌 조각은 asText 가 글자로 바꾸고 없으면 뺀다 */
export function codeOf(c: readonly Piece[], asText: (c: readonly Piece[]) => string = lettersOf): Piece[] {
  const text = c.every((p) => textIn(p) !== null) ? textOf(c) : asText(c);
  return text === '' ? [] : [text];
}

function lettersOf(c: readonly Piece[]): string {
  return c.map((p) => textIn(p) ?? '').join('');
}

/** 종류를 바꾼다. 단계는 그대로다. 코드가 되면 조각은 asText 로 글자가 된다 */
export function reshape(b: Written, shape: Shape, asText?: (c: readonly Piece[]) => string): Written {
  const c = shape.t === 'code' ? codeOf(b.c, asText) : allowsBreaks(shape.t) ? b.c : oneLine(b.c);
  const lang = shape.t === 'code' && shape.lang === undefined && b.t === 'code' ? b.lang : undefined;
  return withIndent({ id: b.id, rev: b.rev, ...shape, ...(lang !== undefined && { lang }), c } as Written, indentOf(b));
}

/** 이어서 쓰는 블럭의 모양. 제목 다음은 텍스트다 */
export function nextShape(b: Written): Shape {
  if (b.t === 'check') return { t: 'check', on: false };
  return { t: b.t === 'heading' || b.t === 'remind' || b.t === 'code' ? 'text' : b.t };
}

/** 저장하는 값만 */
export function bare(b: Block): Record<string, unknown> {
  const { rev: _, ...rest } = b;
  return 'c' in rest ? { ...rest, c: settled(rest.c) } : rest;
}

const FIELDS = ['t', 'indent', 'level', 'on', 'at', 'by', 'lang', 'page', 'file', 'as', 'w', 'view', 'table'] as const;

/** 글을 뺀 값 */
export function shapeKey(b: Block): string {
  const m = b as unknown as Record<string, unknown>;
  return JSON.stringify(FIELDS.map((f) => m[f] ?? null));
}

export function textKey(b: Block): string {
  return 'c' in b ? JSON.stringify(settled(b.c)) : '';
}

/** 저장할 내용이 같으면 같은 글자. 올리는 중인 것은 보지 않는다 */
export function keyOf(b: Block): string {
  return shapeKey(b) + textKey(b);
}

/** 올리는 중인 것 */
export function upsOf(b: Block): string[] {
  if (b.t === 'upload') return [b.up];
  return 'c' in b ? b.c.flatMap((p) => (typeof p !== 'string' && 'up' in p ? [p.up] : [])) : [];
}

/** 다 올린 자리에 파일을 놓는다 */
export function landed(list: readonly Block[], up: string, file: string, meta: FileMeta): Block[] {
  return list.map((b): Block => {
    if (b.t === 'upload') return b.up === up ? fileBlock(b.id, file, meta) : b;
    if (!('c' in b) || !upsOf(b).includes(up)) return b;
    return { ...b, c: b.c.map((p): Piece => (typeof p !== 'string' && 'up' in p && p.up === up ? { file } : p)) };
  });
}

/** 이미지는 썸네일이 된다 */
export function fileBlock(id: string, file: string, meta: FileMeta): FileBlock {
  const b: FileBlock = { id, rev: '', t: 'file', file, as: isImage(meta) ? 'thumb' : 'file' };
  const w = b.as === 'thumb' ? thumbWidth(meta) : undefined;
  return w === undefined ? b : { ...b, w };
}

/** 글자만. 글이 없는 블럭은 빈 글, 블럭이 없으면 null */
export function plainOf(b: Block | null): string | null {
  return b && 'c' in b ? textOf(b.c).replaceAll('￼', '[...]') : b ? '' : null;
}
