import { allowsBreaks, bare, keyOf, ownsDocument, shapeKey, textKey } from './blocks';
import type { Block } from './page';
import { oneLine } from './pieces';

export type Op =
  | { op: 'insert'; after: string | null; block: Record<string, unknown>; page?: { title: string; icon: string | null } }
  | { op: 'set'; rev: string; block: Record<string, unknown> }
  | { op: 'remove'; id: string; rev: string }
  | { op: 'move'; id: string; after: string | null };

/** 새 하위 페이지의 이름 */
export type Births = ReadonlyMap<string, { title: string; icon: string | null }>;

const byId = (list: readonly Block[]): Map<string, Block> => new Map(list.map((b) => [b.id, b]));

/** 순서를 지킨 채 그대로 둘 수 있는 가장 많은 것 */
function longest(order: readonly number[]): Set<number> {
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

function weave(main: string[], other: readonly string[], wanted: ReadonlySet<string>): string[] {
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
 * sent 는 저장됐는지 모른 채 보낸 것이라, 같은 내용이 저장돼 있으면 내가 쓴 것으로 본다
 */
export function merge(
  base: readonly Block[],
  mine: readonly Block[],
  saved: readonly Block[],
  open: ReadonlyMap<string, Conflict>,
  sent: ReadonlyMap<string, ReadonlySet<string>>,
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
        if (!iChanged || ownsDocument(my)) continue;
        out.set(id, my);
        conflicts.set(id, { saved: null });
      }
      continue;
    }
    const theyChanged = was !== undefined && keyOf(was) !== keyOf(now) && !sent.get(id)?.has(keyOf(now));
    if (!iChanged) {
      out.set(id, now);
      if (was && keyOf(was) !== keyOf(now)) changed = true;
    } else if (!theyChanged || keyOf(my) === keyOf(now)) {
      out.set(id, my);
    } else {
      changed = true;
      const myText = textKey(my) !== textKey(was as Block);
      const theirText = textKey(now) !== textKey(was as Block);
      if (myText && theirText && textKey(my) !== textKey(now)) {
        out.set(id, my);
        conflicts.set(id, { saved: now });
      } else if ('c' in my && 'c' in now) {
        const shape = shapeKey(my) !== shapeKey(was as Block) ? my : now;
        const c = myText ? my.c : now.c;
        out.set(id, { ...shape, id, rev: now.rev, c: allowsBreaks(shape.t) ? c : oneLine(c) } as Block);
      } else out.set(id, my);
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
  const ids = (list: readonly Block[]): string[] => list.map((x) => x.id);
  const common = (list: readonly Block[], other: ReadonlyMap<string, Block>): string => ids(list).filter((id) => other.has(id)).join(' ');
  const iMoved = common(base, m) !== common(mine, b);
  if (common(base, s) !== common(saved, b)) changed = true;
  const main = ids(iMoved ? mine : saved).filter((id) => wanted.has(id));
  const order = weave(main, ids(iMoved ? saved : mine), wanted);
  return { blocks: order.flatMap((id) => out.get(id) ?? []), conflicts, changed };
}
