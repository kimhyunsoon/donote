import type { Owner, Piece, Styled } from './page';

// 글 조각의 자리는 글자 하나(서식이 있어도)가 1, 글자가 아닌 조각 하나가 1 이다

export type Mark = 'b' | 'code';
export const MARKS: readonly Mark[] = ['b', 'code'];

export function isStyled(p: Piece): p is Styled {
  return typeof p === 'object' && 's' in p;
}

/** 글자 조각(서식이 있어도)의 글자. 글자가 아니면 null */
export function textIn(p: Piece): string | null {
  return typeof p === 'string' ? p : isStyled(p) ? p.s : null;
}

/** 글자 조각의 서식 이름들. 글자가 아니면 null */
function marksKey(p: Piece): string | null {
  if (typeof p === 'string') return '';
  if (!isStyled(p)) return null;
  return MARKS.filter((m) => p[m]).join(' ');
}

/** 저장하는 모양의 글자 조각. 서식이 없으면 문자열이고 키 순서는 s, b, code 다 */
export function styled(s: string, marks: ReadonlySet<Mark> | readonly Mark[]): Piece {
  const on = new Set(marks);
  if (on.size === 0) return s;
  const out: Styled = { s };
  if (on.has('b')) out.b = true;
  if (on.has('code')) out.code = true;
  return out;
}

export function marksOf(p: Piece): Mark[] {
  return isStyled(p) ? MARKS.filter((m) => p[m]) : [];
}

function size(p: Piece): number {
  return textIn(p)?.length ?? 1;
}

export function lengthOf(pieces: readonly Piece[]): number {
  return pieces.reduce((n, p) => n + size(p), 0);
}

/** 서식이 같은 이웃 글자는 합치고 빈 글자는 뺀다. 저장되는 모양과 같다 */
export function tidy(pieces: readonly Piece[]): Piece[] {
  const out: Piece[] = [];
  for (const raw of pieces) {
    const text = textIn(raw);
    if (text === null) {
      out.push(raw);
      continue;
    }
    if (text === '') continue;
    const p = styled(text, marksOf(raw));
    const last = out.at(-1);
    if (last !== undefined && marksKey(last) === marksKey(p)) out[out.length - 1] = styled((textIn(last) ?? '') + text, marksOf(p));
    else out.push(p);
  }
  return out;
}

/** 저장할 글. 올리는 중인 것은 뺀다 */
export function settled(pieces: readonly Piece[]): Piece[] {
  return tidy(pieces.filter((p) => typeof p === 'string' || !('up' in p)));
}

/** 다른 곳에서 바뀐 글에 올리는 중인 것을 옮긴다 */
export function graft(from: readonly Piece[], to: readonly Piece[]): Piece[] {
  if (!from.some((p) => typeof p !== 'string' && 'up' in p)) return [...to];
  const [before, after] = [textOf(settled(from)), textOf(to)];
  let out = [...to];
  let at = 0;
  let put = 0;
  for (const p of from) {
    if (typeof p === 'string' || isStyled(p)) at += size(p);
    else if (!('up' in p)) at += 1;
    else {
      const to = follow(before, after, at) + put++;
      out = splice(out, to, to, [p]);
    }
  }
  return out;
}

export function slice(pieces: readonly Piece[], from: number, to = Infinity): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const p of pieces) {
    const n = size(p);
    const a = Math.max(0, from - at);
    const b = Math.min(n, to - at);
    const text = textIn(p);
    if (b > a) out.push(text === null ? p : styled(text.slice(a, b), marksOf(p)));
    at += n;
  }
  return out;
}

/** from 부터 to 앞까지를 바꾼다 */
export function splice(pieces: readonly Piece[], from: number, to: number, put: readonly Piece[] = []): Piece[] {
  return tidy([...slice(pieces, 0, from), ...put, ...slice(pieces, to)]);
}

/** 그 자리의 리마인더를 바꾸거나 뺀다. 바꾼 것은 mine 이 건 것이 된다. 리마인더가 아니거나 같으면 null */
export function swapRemind(pieces: readonly Piece[], at: number, when: string | null, mine: Owner = {}): Piece[] | null {
  const [p] = slice(pieces, at, at + 1);
  if (p === undefined || typeof p === 'string' || !('remind' in p) || p.remind === when) return null;
  return splice(pieces, at, at + 1, when === null ? [] : [{ remind: when, ...mine }]);
}

/** 글자만. 글자가 아닌 조각은 한 글자로 센다 */
export function textOf(pieces: readonly Piece[]): string {
  return pieces.map((p) => textIn(p) ?? '￼').join('');
}

export function keyOfPieces(pieces: readonly Piece[]): string {
  return JSON.stringify(pieces);
}

export function samePieces(a: readonly Piece[], b: readonly Piece[]): boolean {
  return a === b || JSON.stringify(tidy(a)) === JSON.stringify(tidy(b));
}

/** 글이 바뀐 뒤에 이 자리가 어디인지 */
export function follow(from: string, to: string, at: number): number {
  const short = Math.min(from.length, to.length);
  let head = 0;
  while (head < short && from[head] === to[head]) head += 1;
  if (at <= head) return at;
  let tail = 0;
  while (tail < short - head && from[from.length - 1 - tail] === to[to.length - 1 - tail]) tail += 1;
  if (at >= from.length - tail) return at + to.length - from.length;
  return Math.min(at, to.length - tail);
}

/** 줄바꿈을 저장하지 못하는 블럭에 넣을 모양 */
export function oneLine(pieces: readonly Piece[]): Piece[] {
  return pieces.map((p) => {
    const text = textIn(p);
    return text === null ? p : styled(text.replace(/\n/g, ' '), marksOf(p));
  });
}

/** 저장할 수 없는 제어 문자를 뺀 글 */
export function clean(text: string): string {
  return text.replace(/\r\n?/g, '\n').replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\ufeff]/g, '');
}

/** from 부터 to 앞까지의 글자가 모두 이 서식인지 */
export function hasMark(pieces: readonly Piece[], from: number, to: number, mark: Mark): boolean {
  const part = slice(pieces, from, to).filter((p) => textIn(p) !== null);
  return part.length > 0 && part.every((p) => isStyled(p) && p[mark] === true);
}

/** from 부터 to 앞까지의 글자에 서식을 켜거나 끈다. 글자가 아닌 조각은 그대로다 */
export function setMark(pieces: readonly Piece[], from: number, to: number, mark: Mark, on: boolean): Piece[] {
  const mid = slice(pieces, from, to).map((p) => {
    const text = textIn(p);
    if (text === null) return p;
    const marks = new Set(marksOf(p));
    if (on) marks.add(mark);
    else marks.delete(mark);
    return styled(text, marks);
  });
  return splice(pieces, from, to, mid);
}

/** 서식을 모두 푼 글자 */
export function unstyled(pieces: readonly Piece[]): Piece[] {
  return tidy(pieces.map((p) => textIn(p) ?? p));
}
