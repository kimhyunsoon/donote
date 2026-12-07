import { indentOf, withIndent } from './outline';
import { allowsBreaks, bare, codeOf, isEmpty, isWritten, keyOf, ownsDocument, shapeKey, textKey, upsOf } from './blocks';
import type { Block } from './page';
import { graft, oneLine } from './pieces';

export type Op =
  | { op: 'insert'; after: string | null; block: Record<string, unknown>; page?: { title: string; icon: string | null } }
  | { op: 'set'; rev: string; block: Record<string, unknown> }
  | { op: 'remove'; id: string; rev: string }
  | { op: 'move'; id: string; after: string | null };

/** 새 하위 페이지의 이름 */
export type Births = ReadonlyMap<string, { title: string; icon: string | null }>;

export const byId = <T extends { id: string }>(list: readonly T[]): Map<string, T> => new Map(list.map((b) => [b.id, b]));

/** 순서를 지킨 채 그대로 둘 수 있는 가장 많은 것 */
export function longest(order: readonly number[]): Set<number> {
  const tails: number[] = [];
  const back: number[] = [];
  order.forEach((v, i) => {
    let lo = 0;
    let hi = tails.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if ((order[tails[mid] as number] as number) < v) lo = mid + 1;
      else hi = mid;
    }
    back[i] = lo > 0 ? (tails[lo - 1] as number) : -1;
    tails[lo] = i;
  });
  const out = new Set<number>();
  for (let i = tails.at(-1) ?? -1; i >= 0; i = back[i] as number) out.add(order[i] as number);
  return out;
}

/** from 을 to 로 바꾸는 연산. 하위 페이지와 표는 지우지 않는다 */
export function diff(from: readonly Block[], to: readonly Block[], births: Births): Op[] {
  const ops: Op[] = [];
  const before = byId(from);
  const after = byId(to);
  const rest = from.filter((b) => after.has(b.id) || ownsDocument(b));
  for (const b of from) if (!after.has(b.id) && !ownsDocument(b)) ops.push({ op: 'remove', id: b.id, rev: b.rev });
  const place = new Map(rest.map((b, i) => [b.id, i]));
  const stay = longest(to.flatMap((b) => place.get(b.id) ?? []));
  let prev: string | null = null;
  for (const b of to) {
    const old = before.get(b.id);
    if (!old) {
      const birth = b.t === 'page' ? births.get(b.page) : undefined;
      ops.push({ op: 'insert', after: prev, block: bare(b), ...(birth && { page: birth }) });
    } else {
      if (!stay.has(place.get(b.id) as number)) ops.push({ op: 'move', id: b.id, after: prev });
      if (keyOf(old) !== keyOf(b)) ops.push({ op: 'set', rev: old.rev, block: bare(b) });
    }
    prev = b.id;
  }
  return ops;
}

/** 저장된 연산을 적용한 모양. revs 는 서버가 준 해시다 */
export function applied(from: readonly Block[], ops: readonly Op[], revs: Readonly<Record<string, string>>): Block[] {
  let list = [...from];
  const put = (b: Block, after: string | null): void => {
    list.splice(after === null ? 0 : list.findIndex((x) => x.id === after) + 1, 0, b);
  };
  for (const o of ops) {
    if (o.op === 'remove') list = list.filter((b) => b.id !== o.id);
    else if (o.op === 'move') {
      const b = list.find((x) => x.id === o.id);
      list = list.filter((x) => x.id !== o.id);
      if (b) put(b, o.after);
    } else {
      const b = { ...o.block, rev: revs[o.block.id as string] ?? '' } as unknown as Block;
      if (o.op === 'insert') put(b, o.after);
      else list = list.map((x) => (x.id === b.id ? b : x));
    }
  }
  return list;
}

/** 내 것과 저장된 것이 같은 글을 다르게 바꿨다. 지워졌으면 saved 가 null */
export interface Conflict {
  saved: Block | null;
}

export interface Merged {
  blocks: Block[];
  conflicts: Map<string, Conflict>;
  /** 다른 곳의 변경이 들어왔는지 */
  changed: boolean;
}

/** 다른 곳의 블럭을 받되 내가 올리는 중인 것은 남긴다 */
export function keepUps(my: Block, now: Block): Block {
  return 'c' in my && 'c' in now ? ({ ...now, c: graft(my.c, now.c) } as Block) : now;
}

/** 같은 파일의 모양과 크기를 따로 합친다 */
function mixFiles(was: Block, my: Block, now: Block): Block | null {
  if (was.t !== 'file' || my.t !== 'file' || now.t !== 'file') return null;
  if (my.file !== was.file || now.file !== was.file) return null;
  const { w: _, ...rest } = now;
  const as = my.as !== was.as ? my.as : now.as;
  // 크기는 썸네일인 채로 바꾼 쪽의 것
  const w = my.as === 'thumb' && my.w !== was.w ? my.w : now.w;
  return as === 'thumb' && w !== undefined ? { ...rest, as, w } : { ...rest, as };
}

export const ids = (list: readonly { id: string }[]): string[] => list.map((x) => x.id);

/** 둘 다 가진 것의 순서가 다른지 */
export function reordered(a: readonly { id: string }[], b: readonly { id: string }[]): boolean {
  const [inA, inB] = [byId(a), byId(b)];
  return ids(a).filter((id) => inB.has(id)).join(' ') !== ids(b).filter((id) => inA.has(id)).join(' ');
}

/** main 의 순서에 other 에만 있는 것을 끼운다 */
export function weave(main: string[], other: readonly string[], wanted: ReadonlySet<string>): string[] {
  const out = [...main];
  const has = new Set(main);
  other.forEach((id, i) => {
    if (has.has(id) || !wanted.has(id)) return;
    let at = 0;
    for (let j = i - 1; j >= 0; j--) {
      const k = out.indexOf(other[j] as string);
      if (k >= 0) {
        at = k + 1;
        break;
      }
    }
    out.splice(at, 0, id);
    has.add(id);
  });
  return out;
}

/**
 * 내 편집과 다른 곳의 편집을 합친다. base 는 마지막으로 함께 보던 것이다.
 * sent 는 저장됐는지 모른 채 보낸 것이라, 같은 내용이 저장돼 있으면 내가 쓴 것으로 본다.
 * writing 은 쓰던 블럭이라, 다른 곳에서 지웠으면 이미 저장한 글이라도 물어본다
 */
export function merge(
  base: readonly Block[],
  mine: readonly Block[],
  saved: readonly Block[],
  open: ReadonlyMap<string, Conflict>,
  sent: ReadonlyMap<string, ReadonlySet<string>>,
  writing: string | null,
): Merged {
  const b = byId(base);
  const m = byId(mine);
  const s = byId(saved);
  const out = new Map<string, Block>();
  const conflicts = new Map<string, Conflict>();
  let changed = false;

  for (const [id, my] of m) {
    const was = b.get(id);
    const now = s.get(id);
    if (open.has(id)) {
      out.set(id, my);
      if (!now || keyOf(now) !== keyOf(my)) conflicts.set(id, { saved: now ?? null });
      continue;
    }
    const iChanged = !was || keyOf(was) !== keyOf(my);
    if (!now) {
      if (!was) out.set(id, my);
      else {
        changed = true;
        // 올리는 중인 것이 있으면 말없이 버리지 않는다
        const kept = iChanged || upsOf(my).length > 0 || (id === writing && isWritten(my) && !isEmpty(my));
        if (!kept || ownsDocument(my)) continue;
        out.set(id, my);
        conflicts.set(id, { saved: null });
      }
      continue;
    }
    const theyChanged = was !== undefined && keyOf(was) !== keyOf(now) && !sent.get(id)?.has(keyOf(now));
    if (!iChanged) {
      out.set(id, keepUps(my, now));
      if (was && keyOf(was) !== keyOf(now)) changed = true;
    } else if (!theyChanged || keyOf(my) === keyOf(now)) {
      out.set(id, my);
    } else {
      changed = true;
      // 들여쓰기는 따로 합친다
      const indent = indentOf(my) !== indentOf(was as Block) ? indentOf(my) : indentOf(now);
      const [w, m0, n] = [withIndent(was as Block, 0), withIndent(my, 0), withIndent(now, 0)];
      const myText = textKey(m0) !== textKey(w);
      const theirText = textKey(n) !== textKey(w);
      let one: Block;
      if (keyOf(m0) === keyOf(w)) one = keepUps(my, now);
      else if (keyOf(n) === keyOf(w) || keyOf(m0) === keyOf(n)) one = { ...my, rev: now.rev };
      else if (myText && theirText && textKey(m0) !== textKey(n)) {
        one = my;
        conflicts.set(id, { saved: now });
      } else if ('c' in m0 && 'c' in n) {
        const shape = shapeKey(m0) !== shapeKey(w) ? m0 : n;
        const c = myText ? m0.c : graft(m0.c, n.c);
        one = { ...shape, id, rev: now.rev, c: shape.t === 'code' ? codeOf(c) : allowsBreaks(shape.t) ? c : oneLine(c) } as Block;
      } else one = mixFiles(w, m0, n) ?? my;
      out.set(id, withIndent(one, indent));
    }
  }
  for (const [id, now] of s) {
    if (m.has(id)) continue;
    const was = b.get(id);
    // 내가 지웠다. 그사이 다른 곳에서 바꿨으면 되살린다
    const mineGone = was ? keyOf(was) === keyOf(now) || sent.get(id)?.has(keyOf(now)) : sent.has(id);
    if (mineGone) continue;
    out.set(id, now);
    changed = true;
  }

  const wanted = new Set(out.keys());
  const iMoved = reordered(base, mine);
  if (reordered(base, saved)) changed = true;
  const main = ids(iMoved ? mine : saved).filter((id) => wanted.has(id));
  const order = weave(main, ids(iMoved ? saved : mine), wanted);
  return { blocks: order.flatMap((id) => out.get(id) ?? []), conflicts, changed };
}

/** 이 순서로 다시 놓는다. 순서에 없는 것은 원래 이웃 곁에 둔다 */
export function arrange<T extends { id: string }>(list: readonly T[], order: readonly string[]): T[] {
  const all = byId(list);
  const main = order.filter((id) => all.has(id));
  return weave(main, ids(list), new Set(all.keys())).flatMap((id) => all.get(id) ?? []);
}

export interface Withheld {
  blocks: Block[];
  /** 그 블럭의 글을 아직 받지 않았는지 */
  late: boolean;
  /** 순서를 아직 받지 않았는지 */
  moved: boolean;
  /** 저장된 것에는 없는 블럭을 남겨 두었는지 */
  gone: boolean;
}

/**
 * 조합 중인 블럭은 아직 바뀌지 않은 것으로 본다. 그 블럭의 글과 자리를 건드리면 조합이 끊긴다.
 * 순서가 바뀌었으면 순서도 나중에 받는다
 */
export function withhold(base: readonly Block[], saved: readonly Block[], id: string, sent: ReadonlySet<string> | undefined): Withheld {
  const was = base.find((b) => b.id === id);
  const now = saved.find((b) => b.id === id);
  const gone = was !== undefined && now === undefined;
  const differs = was !== undefined && now !== undefined && keyOf(was) !== keyOf(now) && !sent?.has(keyOf(now));
  let list: Block[] = differs ? saved.map((b) => (b.id === id ? was : b)) : [...saved];
  if (gone) list.push(was);
  const moved = reordered(base, saved);
  if (moved) list = arrange(list, ids(base));
  else if (gone) list = arrange(list, weave(ids(saved), ids(base), new Set([id])));
  return { blocks: list, late: gone || differs, moved, gone };
}

/** 지난 모양에 그 뒤 다른 곳에서 바뀐 것(base 에서 saved 로)을 얹는다 */
export function rebase(base: readonly Block[], past: readonly Block[], saved: readonly Block[]): Block[] {
  const [b, p, s] = [byId(base), byId(past), byId(saved)];
  const out: Block[] = [];
  for (const old of past) {
    const was = b.get(old.id);
    const now = s.get(old.id);
    if (was && !now) continue;
    out.push(now && (!was || keyOf(was) !== keyOf(now)) ? keepUps(old, now) : old);
  }
  for (const now of saved) if (!p.has(now.id) && !b.has(now.id)) out.push(now);
  const wanted = new Set(ids(out));
  const [main, other] = reordered(base, saved) ? [saved, past] : [past, saved];
  return arrange(out, weave(ids(main).filter((id) => wanted.has(id)), ids(other), wanted));
}

/** 이 블럭들은 지금 모양 그대로 둔다 */
export function pin(list: readonly Block[], now: readonly Block[], keep: ReadonlySet<string>): Block[] {
  const fixed = byId(now.filter((b) => keep.has(b.id)));
  const out = list.map((b) => fixed.get(b.id) ?? b);
  const has = new Set(ids(out));
  out.push(...[...fixed.values()].filter((b) => !has.has(b.id)));
  return arrange(out, weave(ids(list), ids(now), new Set(ids(out))));
}

export function sameBlocks(a: readonly Block[], b: readonly Block[]): boolean {
  const key = (x: Block): string => keyOf(x) + upsOf(x).join(' ');
  return a.length === b.length && a.every((x, i) => x.id === b[i]?.id && key(x) === key(b[i] as Block));
}
