import type { Block } from './page';

// 블럭은 평평한 목록이고 들여쓰기 단계로 안팎을 나눈다. 블럭의 안쪽은 바로 뒤에 이어진 더 깊은 블럭이다

export const MAX_INDENT = 6;

/** 저장된 단계 */
export function indentOf(b: Block): number {
  return b.indent ?? 0;
}

/** 단계를 바꾼 블럭. 0 이면 키를 빼고, 아니면 저장된 모양처럼 t 바로 뒤에 둔다 */
export function withIndent<T extends Block>(b: T, n: number): T {
  if (indentOf(b) === n && (n > 0 || !('indent' in b))) return b;
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(b)) {
    if (k === 'indent') continue;
    out[k] = v;
    if (k === 't' && n > 0) out.indent = Math.min(n, MAX_INDENT);
  }
  return out as T;
}

/** 보이는 단계. 앞 블럭보다 한 단계까지만 깊다 */
export function depthsOf(blocks: readonly Block[]): number[] {
  let prev = -1;
  return blocks.map((b) => (prev = Math.max(0, Math.min(indentOf(b), prev + 1, MAX_INDENT))));
}

/** i 번째 블럭과 그 안쪽의 끝(다음 자리) */
export function endOf(depths: readonly number[], i: number): number {
  const d = depths[i] ?? 0;
  let j = i + 1;
  while (j < depths.length && (depths[j] ?? 0) > d) j += 1;
  return j;
}

/** 고른 블럭에 안쪽까지 더한다. 순서는 목록 순서 */
export function withInside(blocks: readonly Block[], ids: readonly string[]): string[] {
  const depths = depthsOf(blocks);
  const out = new Set<string>();
  blocks.forEach((b, i) => {
    if (!ids.includes(b.id) || out.has(b.id)) return;
    for (let j = i; j < endOf(depths, i); j++) out.add((blocks[j] as Block).id);
  });
  return blocks.filter((b) => out.has(b.id)).map((b) => b.id);
}

/** 접힌 토글 안에 있어 보이지 않는 블럭 */
export function hiddenOf(blocks: readonly Block[], open: (id: string) => boolean): Set<string> {
  const depths = depthsOf(blocks);
  const out = new Set<string>();
  let i = 0;
  while (i < blocks.length) {
    const b = blocks[i] as Block;
    const end = endOf(depths, i);
    if (b.t === 'toggle' && !open(b.id)) {
      for (let j = i + 1; j < end; j++) out.add((blocks[j] as Block).id);
      i = end;
    } else i += 1;
  }
  return out;
}

/** 이 블럭을 감싼 블럭들. 가까운 것부터 */
export function parentsOf(blocks: readonly Block[], id: string): Block[] {
  const depths = depthsOf(blocks);
  const i = blocks.findIndex((b) => b.id === id);
  const out: Block[] = [];
  let d = depths[i] ?? 0;
  for (let j = i - 1; j >= 0 && d > 0; j--) {
    if ((depths[j] ?? 0) < d) {
      out.push(blocks[j] as Block);
      d = depths[j] ?? 0;
    }
  }
  return out;
}

/** 블럭마다 단계와 리스트의 표시. 번호는 같은 단계의 이어진 번호 리스트끼리 센다.
 * 표시의 모양은 들여쓰기 단계가 아니라 이 블럭을 감싼 같은 종류의 리스트 수로 정한다 */
export interface Mark {
  depth: number;
  /** 번호 리스트는 '1.' 'a.' 'i.', 점 리스트는 '●' '○' '■' */
  marker: string;
}

/** 점 리스트의 표시 */
const BULLETS = ['●', '○', '■'];

/** 점 리스트 표시의 모양 번호(0, 1, 2) */
export function bulletShape(marker: string): number {
  return Math.max(0, BULLETS.indexOf(marker));
}

export function marksOf(blocks: readonly Block[]): Mark[] {
  const depths = depthsOf(blocks);
  const counts: number[] = [];
  /** 지금 블럭을 감싼 블럭들의 종류. 자리는 단계다 */
  const around: string[] = [];
  return blocks.map((b, i) => {
    const d = depths[i] ?? 0;
    counts.length = d + 1;
    counts[d] = b.t === 'number' ? (counts[d] ?? 0) + 1 : 0;
    around.length = d;
    const level = around.filter((t) => t === b.t).length;
    around[d] = b.t;
    const marker = b.t === 'number' ? numberLabel(counts[d] ?? 1, level) : b.t === 'bullet' ? (BULLETS[level % 3] as string) : '';
    return { depth: d, marker };
  });
}

/** 리스트 안의 리스트마다 1. a. i. 를 되풀이한다 */
export function numberLabel(n: number, level: number): string {
  const kind = level % 3;
  if (kind === 0) return `${n}.`;
  if (kind === 1) return `${letters(n)}.`;
  return `${roman(n)}.`;
}

function letters(n: number): string {
  let s = '';
  for (let k = n; k > 0; k = Math.floor((k - 1) / 26)) s = String.fromCharCode(97 + ((k - 1) % 26)) + s;
  return s;
}

function roman(n: number): string {
  if (n >= 4000) return String(n);
  const parts: [number, string][] = [
    [1000, 'm'], [900, 'cm'], [500, 'd'], [400, 'cd'], [100, 'c'], [90, 'xc'], [50, 'l'], [40, 'xl'], [10, 'x'], [9, 'ix'], [5, 'v'], [4, 'iv'], [1, 'i'],
  ];
  let s = '';
  let k = n;
  for (const [v, r] of parts) {
    while (k >= v) {
      s += r;
      k -= v;
    }
  }
  return s;
}
