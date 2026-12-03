import type { Piece } from './page';

// 글 조각의 자리는 글자 하나가 1, 글자가 아닌 조각 하나가 1 이다

export function lengthOf(pieces: readonly Piece[]): number {
  return pieces.reduce((n, p) => n + (typeof p === 'string' ? p.length : 1), 0);
}

/** 이웃한 글자는 합치고 빈 글자는 뺀다. 저장되는 모양과 같다 */
export function tidy(pieces: readonly Piece[]): Piece[] {
  const out: Piece[] = [];
  for (const p of pieces) {
    const last = out.at(-1);
    if (typeof p !== 'string') out.push(p);
    else if (p === '') continue;
    else if (typeof last === 'string') out[out.length - 1] = last + p;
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
    if (typeof p === 'string') at += p.length;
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
    const n = typeof p === 'string' ? p.length : 1;
    const a = Math.max(0, from - at);
    const b = Math.min(n, to - at);
    if (b > a) out.push(typeof p === 'string' ? p.slice(a, b) : p);
    at += n;
  }
  return out;
}

/** from 부터 to 앞까지를 바꾼다 */
export function splice(pieces: readonly Piece[], from: number, to: number, put: readonly Piece[] = []): Piece[] {
  return tidy([...slice(pieces, 0, from), ...put, ...slice(pieces, to)]);
}

/** 그 자리의 리마인더를 바꾸거나 뺀다. 리마인더가 아니거나 같으면 null */
export function swapRemind(pieces: readonly Piece[], at: number, when: string | null): Piece[] | null {
  const [p] = slice(pieces, at, at + 1);
  if (p === undefined || typeof p === 'string' || !('remind' in p) || p.remind === when) return null;
  return splice(pieces, at, at + 1, when === null ? [] : [{ remind: when }]);
}

/** 글자만. 글자가 아닌 조각은 한 글자로 센다 */
export function textOf(pieces: readonly Piece[]): string {
  return pieces.map((p) => (typeof p === 'string' ? p : '￼')).join('');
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
  return pieces.map((p) => (typeof p === 'string' ? p.replace(/\n/g, ' ') : p));
}

/** 저장할 수 없는 제어 문자를 뺀 글 */
export function clean(text: string): string {
  return text.replace(/\r\n?/g, '\n').replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\ufeff]/g, '');
}
