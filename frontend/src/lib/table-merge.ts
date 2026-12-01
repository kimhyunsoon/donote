import { autoName } from './columns';
import type { Kind } from './kinds';
import { arrange, byId, ids, reordered, weave } from './merge';
import { own, type CellValue, type Column, type Row, type Table } from './page';
import { graft } from './pieces';
import { cellKey, cellUps, colKey, fits, setCell, withCell, type CellAt } from './table';

/** 다른 곳과 어긋난 것. 어느 쪽을 쓸지 고른다 */
export type Clash =
  | { what: 'cell'; row: string; col: string; saved: CellValue | undefined }
  /** 다른 곳에서 지운 행 */
  | { what: 'row'; row: string }
  /** 다른 곳에서 지운 열 */
  | { what: 'col'; col: string }
  | { what: 'alias'; col: string; saved: string | undefined }
  | { what: 'kind'; col: string; kind: string; saved: string };

export type Clashes = ReadonlyMap<string, Clash>;

export function clashKey(c: Clash): string {
  switch (c.what) {
    case 'cell':
      return `cell ${c.row} ${c.col}`;
    case 'row':
      return `row ${c.row}`;
    case 'kind':
      return `kind ${c.col} ${c.kind}`;
    default:
      return `${c.what} ${c.col}`;
  }
}

/** 저장됐는지 모른 채 보낸 것. 칸은 `행 열`, 행과 열은 그 id */
export type SentCells = ReadonlyMap<string, ReadonlySet<string>>;

export interface MergedTable {
  table: Table;
  clashes: Map<string, Clash>;
  /** 다른 곳의 변경이 들어왔는지 */
  changed: boolean;
  /** 넣을 곳이 없어져 버린 것이 있는지 */
  lost: boolean;
}

/** 다른 곳의 칸을 받되 내가 올리는 중인 것은 남긴다 */
export function keepCellUps(my: CellValue | undefined, now: CellValue | undefined): CellValue | undefined {
  if (!Array.isArray(my) || cellUps(my).length === 0) return now;
  return graft(my, Array.isArray(now) ? now : []);
}

const kindKey = (k: Kind): string => JSON.stringify([k.name, k.color]);

interface MergedKinds {
  kinds: Kind[];
  /** 다른 곳에서 같은 이름으로 만든 구분 */
  swap: Map<string, string>;
  clashes: Clash[];
  changed: boolean;
  lost: boolean;
}

function mergeKinds(col: string, base: readonly Kind[], mine: readonly Kind[], saved: readonly Kind[], open: Clashes): MergedKinds {
  const [b, m, s] = [byId(base), byId(mine), byId(saved)];
  const out = new Map<string, Kind>();
  const swap = new Map<string, string>();
  const clashes: Clash[] = [];
  let changed = false;
  let lost = false;
  for (const [id, my] of m) {
    const was = b.get(id);
    const now = s.get(id);
    if (!now && was) {
      // 지운 쪽을 따른다
      changed = true;
      lost ||= kindKey(was) !== kindKey(my);
      continue;
    }
    if (!now) {
      const same = saved.find((k) => k.name === my.name && !m.has(k.id));
      if (same) swap.set(id, same.id);
      else out.set(id, my);
      continue;
    }
    const from = was ?? now;
    const key = `kind ${col} ${id}`;
    const clashed = my.name !== now.name && (open.has(key) || (my.name !== from.name && now.name !== from.name));
    if (clashed) clashes.push({ what: 'kind', col, kind: id, saved: now.name });
    const name = clashed || my.name !== from.name ? my.name : now.name;
    const color = my.color !== from.color ? my.color : now.color;
    if (was && kindKey(was) !== kindKey(now)) changed = true;
    out.set(id, { id, name, color });
  }
  for (const [id, now] of s) {
    if (m.has(id) || b.has(id)) continue;
    out.set(id, now);
    changed = true;
  }
  const wanted = new Set(out.keys());
  if (reordered(base, saved)) changed = true;
  const [main, other] = reordered(base, mine) ? [mine, saved] : [saved, mine];
  const order = weave(ids(main).filter((id) => wanted.has(id)), ids(other), wanted);
  const kinds = order.flatMap((id) => out.get(id) ?? []);
  return { kinds, swap, clashes, changed, lost };
}

/**
 * 저장할 수 있는 모양으로 다듬는다. 같은 이름의 구분과 열이 없고, 칸에는 그 열의 값만 있다.
 * saved 에 이미 있는 이름은 바꾸지 않는다
 */
export function tidyTable(t: Table, saved: Table | undefined): Table {
  const old = new Map((saved?.cols ?? []).map((c) => [c.id, c]));
  const here = t.cols.filter((c) => old.has(c.id));
  // 남은 열이 없으면 지울 열의 이름도 아직 쓰는 이름이다
  const names = new Set((here.length > 0 ? here : (saved?.cols ?? [])).map((c) => c.name));
  const cols = t.cols.map((c): Column => {
    let next = c;
    if (!old.has(c.id)) {
      const name = autoName(c.t, [...names]);
      // 이미 쓰는 이름만 바꾼다
      if (names.has(c.name)) next = { ...next, name };
      names.add(next.name);
    }
    if (!next.kinds) return next;
    // 저장된 이름 그대로인 구분은 이름을 지킨다
    const was = byId(old.get(c.id)?.kinds ?? []);
    const keeps = (k: Kind): boolean => was.get(k.id)?.name === k.name;
    const used = new Set(next.kinds.filter(keeps).map((k) => k.name));
    let renamed = false;
    const kinds = next.kinds.map((k) => {
      if (keeps(k)) return k;
      let name = k.name;
      for (let n = 2; used.has(name); n += 1) name = `${k.name} ${n}`;
      used.add(name);
      renamed ||= name !== k.name;
      return name === k.name ? k : { ...k, name };
    });
    return renamed ? { ...next, kinds } : next;
  });
  const known = byId(cols);
  const same = cols.every((c, i) => c === t.cols[i]);
  let touched = false;
  const rows = t.rows.map((r) => {
    let out = r;
    for (const key of Object.keys(r)) {
      if (key === 'id') continue;
      const c = known.get(key);
      if (c && fits(c, r[key])) continue;
      out = withCell(out, key, undefined);
      touched = true;
    }
    return out;
  });
  return same && !touched ? t : { ...t, cols: same ? t.cols : cols, rows: touched ? rows : t.rows };
}

/** 여러 칸이 바뀌었는지 볼 때 쓰는 행의 글자 */
const rowKey = (r: Row, cols: readonly Column[]): string => cols.map((c) => cellKey(own(r, c.id))).join('\n');

/**
 * 내 표와 다른 곳의 표를 칸마다 합친다. base 는 마지막으로 함께 보던 것이다.
 * writing 은 고치던 칸이라, 그 행이나 열을 다른 곳에서 지웠으면 이미 저장한 것이라도 물어본다
 */
export function mergeTable(base: Table, mine: Table, saved: Table, open: Clashes, sent: SentCells, writing: CellAt | null): MergedTable {
  const clashes = new Map<string, Clash>();
  const clash = (c: Clash): void => void clashes.set(clashKey(c), c);
  const sentHas = (key: string, v: string): boolean => sent.get(key)?.has(v) ?? false;
  let changed = false;
  let lost = false;

  const [bc, mc, sc] = [byId(base.cols), byId(mine.cols), byId(saved.cols)];
  const [br, mr, sr] = [byId(base.rows), byId(mine.rows), byId(saved.rows)];

  // 열
  const cols = new Map<string, Column>();
  const swaps = new Map<string, Map<string, string>>();
  const touchedCol = (id: string): boolean =>
    mine.rows.some((r) => {
      const v = own(r, id);
      return cellUps(v).length > 0 || cellKey(v) !== cellKey(own(br.get(r.id) ?? { id: '' }, id));
    });
  for (const [id, my] of mc) {
    const was = bc.get(id);
    const now = sc.get(id);
    if (!now) {
      if (!was) {
        cols.set(id, my);
        continue;
      }
      changed = true;
      if (open.has(`col ${id}`) || colKey(was) !== colKey(my) || writing?.col === id || touchedCol(id)) {
        cols.set(id, my);
        clash({ what: 'col', col: id });
      }
      continue;
    }
    const from = was ?? now;
    if (my.t !== now.t) {
      changed = true;
      lost ||= touchedCol(id);
      cols.set(id, now);
      continue;
    }
    if (was && colKey(was) !== colKey(now)) changed = true;
    let alias = my.alias !== from.alias ? my.alias : now.alias;
    if (my.alias !== now.alias && (open.has(`alias ${id}`) || (my.alias !== from.alias && now.alias !== from.alias))) {
      alias = my.alias;
      clash({ what: 'alias', col: id, saved: now.alias });
    }
    const next: Column = { id, t: now.t, name: now.name };
    if (alias) next.alias = alias;
    if (now.t === 'kind') {
      const k = mergeKinds(id, from.kinds ?? [], my.kinds ?? [], now.kinds ?? [], open);
      next.kinds = k.kinds;
      if (k.swap.size > 0) swaps.set(id, k.swap);
      k.clashes.forEach(clash);
      changed ||= k.changed;
      lost ||= k.lost;
    }
    cols.set(id, next);
  }
  for (const [id, now] of sc) {
    if (mc.has(id)) continue;
    const was = bc.get(id);
    if (!was && sent.has(id)) continue;
    // 내가 지운 열을 그사이 고쳤으면 되살린다
    const same = was && colKey(was) === colKey(now) && saved.rows.every((r) => cellKey(own(r, id)) === cellKey(own(br.get(r.id) ?? { id: '' }, id)));
    if (same) continue;
    cols.set(id, now);
    changed = true;
  }
  if (cols.size === 0) for (const c of saved.cols) cols.set(c.id, c);
  const colOrder = order(base.cols, mine.cols, saved.cols, new Set(cols.keys()));
  changed ||= colOrder.changed;
  const outCols = colOrder.ids.flatMap((id) => cols.get(id) ?? []);

  // 행
  const rows = new Map<string, Row>();
  const value = (c: Column, v: CellValue | undefined): CellValue | undefined => {
    const to = typeof v === 'string' ? swaps.get(c.id)?.get(v) : undefined;
    return to ?? v;
  };
  const theirs = (r: Row, was: Row): boolean => saved.cols.some((c) => {
    const key = cellKey(own(r, c.id));
    return key !== cellKey(own(was, c.id)) && !sentHas(`${r.id} ${c.id}`, key);
  });
  for (const [id, my] of mr) {
    const was = br.get(id);
    const now = sr.get(id);
    if (!now) {
      if (was) {
        changed = true;
        const touched = rowKey(my, mine.cols) !== rowKey(was, mine.cols) || Object.values(my).some((v) => cellUps(v).length > 0);
        if (!open.has(`row ${id}`) && !touched && writing?.row !== id) continue;
        clash({ what: 'row', row: id });
      }
      let out: Row = { id };
      for (const c of outCols) out = withCell(out, c.id, value(c, own(my, c.id)));
      rows.set(id, out);
      continue;
    }
    let out: Row = { id };
    for (const c of outCols) {
      const [v, w, n] = [value(c, own(my, c.id)), was && own(was, c.id), own(now, c.id)];
      const put = (x: CellValue | undefined): void => void (out = withCell(out, c.id, x));
      const mineCol = mc.get(c.id);
      if (!sc.has(c.id)) put(v);
      else if (!mineCol || mineCol.t !== c.t) put(n);
      else if (cellKey(v) === cellKey(n)) put(v);
      else {
        const key = `${id} ${c.id}`;
        // 응답을 받지 못한 새 행이나 새 열은 보낸 것을 함께 보던 것으로 친다
        const known = was !== undefined && bc.has(c.id);
        const iChanged = known ? cellKey(v) !== cellKey(w) : !sentHas(key, cellKey(v));
        const theyChanged = known ? cellKey(n) !== cellKey(w) && !sentHas(key, cellKey(n)) : !sentHas(key, cellKey(n)) && sent.has(key);
        if (known && cellKey(n) !== cellKey(w)) changed = true;
        if (open.has(`cell ${key}`) || (iChanged && theyChanged)) {
          if (fits(c, v)) {
            put(v);
            clash({ what: 'cell', row: id, col: c.id, saved: n });
          } else {
            // 고른 구분이 그사이 지워졌다
            put(n);
            lost = true;
          }
        } else if (iChanged) {
          if (!fits(c, v)) lost = true;
          put(fits(c, v) ? v : n);
        } else put(keepCellUps(v, n));
      }
    }
    rows.set(id, out);
  }
  for (const [id, now] of sr) {
    if (mr.has(id)) continue;
    const was = br.get(id);
    // 내가 지웠다. 그사이 다른 곳에서 바꿨으면 되살린다
    if (was ? !theirs(now, was) : sent.has(id)) continue;
    let out: Row = { id };
    for (const c of outCols) out = withCell(out, c.id, own(now, c.id));
    rows.set(id, out);
    changed = true;
  }
  const rowOrder = order(base.rows, mine.rows, saved.rows, new Set(rows.keys()));
  changed ||= rowOrder.changed;
  const table = { rev: saved.rev, cols: outCols, rows: rowOrder.ids.flatMap((id) => rows.get(id) ?? []) };
  return { table: tidyTable(table, saved), clashes, changed, lost };
}

type Ided = { id: string };

/** 내가 순서를 바꿨으면 내 순서, 아니면 저장된 순서 */
function order(base: readonly Ided[], mine: readonly Ided[], saved: readonly Ided[], wanted: ReadonlySet<string>): { ids: string[]; changed: boolean } {
  const [main, other] = reordered(base, mine) ? [mine, saved] : [saved, mine];
  return { ids: weave(ids(main).filter((id) => wanted.has(id)), ids(other), wanted), changed: reordered(base, saved) };
}

export interface WithheldCell {
  table: Table;
  /** 그 칸을 아직 받지 않았는지 */
  late: boolean;
  /** 순서를 아직 받지 않았는지 */
  moved: boolean;
  /** 저장된 것에는 없는 행이나 열을 남겨 두었는지 */
  noRow: boolean;
  noCol: boolean;
}

/** 조합 중인 칸과 그 행과 열은 아직 바뀌지 않은 것으로 본다 */
export function withholdCell(base: Table, saved: Table, at: CellAt, sent: ReadonlySet<string> | undefined): WithheldCell {
  const col = base.cols.find((c) => c.id === at.col);
  const row = base.rows.find((r) => r.id === at.row);
  if (!col || !row) return { table: saved, late: false, moved: false, noRow: false, noCol: false };
  const nowCol = saved.cols.find((c) => c.id === at.col);
  const nowRow = saved.rows.find((r) => r.id === at.row);
  const noCol = !nowCol || nowCol.t !== col.t;
  const noRow = !nowRow;
  const was = own(row, at.col);
  const now = nowRow && own(nowRow, at.col);
  const differs = cellKey(was) !== cellKey(now) && !sent?.has(cellKey(now));
  const moved = reordered(base.rows, saved.rows) || reordered(base.cols, saved.cols);
  let out: Table = saved;
  if (noCol) out = { ...out, cols: [...out.cols.filter((c) => c.id !== at.col), col], rows: out.rows.map((r) => withCell(r, at.col, own(base.rows.find((x) => x.id === r.id) ?? { id: '' }, at.col))) };
  if (noRow) out = { ...out, rows: [...out.rows, row] };
  if (noCol || noRow || differs) out = setCell(out, at.row, at.col, was);
  const colOrder = moved || noCol ? weave(ids(base.cols).filter((id) => out.cols.some((c) => c.id === id)), ids(out.cols), new Set(ids(out.cols))) : ids(out.cols);
  const rowOrder = moved || noRow ? weave(ids(base.rows).filter((id) => out.rows.some((r) => r.id === id)), ids(out.rows), new Set(ids(out.rows))) : ids(out.rows);
  out = { ...out, cols: arrange(out.cols, colOrder), rows: arrange(out.rows, rowOrder) };
  return { table: out, late: differs || noRow || noCol, moved, noRow, noCol };
}

/** 지난 모양에 그 뒤 다른 곳에서 바뀐 것(base 에서 saved 로)을 얹는다 */
export function rebaseTable(base: Table, past: Table, saved: Table): Table {
  if (base === saved) return past;
  const [bc, pc, sc] = [byId(base.cols), byId(past.cols), byId(saved.cols)];
  const cols: Column[] = [];
  for (const old of past.cols) {
    const was = bc.get(old.id);
    const now = sc.get(old.id);
    if (was && !now) continue;
    cols.push(now && (!was || colKey(was) !== colKey(now)) ? now : old);
  }
  for (const now of saved.cols) if (!pc.has(now.id) && !bc.has(now.id)) cols.push(now);
  if (cols.length === 0) cols.push(...saved.cols);
  const [br, pr, sr] = [byId(base.rows), byId(past.rows), byId(saved.rows)];
  const rows: Row[] = [];
  for (const old of past.rows) {
    const was = br.get(old.id);
    const now = sr.get(old.id);
    if (was && !now) continue;
    let out: Row = { id: old.id };
    for (const c of cols) {
      const v = own(old, c.id);
      const n = now && own(now, c.id);
      const theirs = now && sc.has(c.id) && (!was || cellKey(n) !== cellKey(own(was, c.id)));
      out = withCell(out, c.id, theirs ? keepCellUps(v, n) : v);
    }
    rows.push(out);
  }
  for (const now of saved.rows) {
    if (pr.has(now.id) || br.has(now.id)) continue;
    let out: Row = { id: now.id };
    for (const c of cols) out = withCell(out, c.id, own(now, c.id));
    rows.push(out);
  }
  const place = <T extends Ided>(list: T[], b: readonly Ided[], p: readonly Ided[], s: readonly Ided[]): T[] => {
    const wanted = new Set(ids(list));
    const [main, other] = reordered(b, s) ? [s, p] : [p, s];
    return arrange(list, weave(ids(main).filter((id) => wanted.has(id)), ids(other), wanted));
  };
  const out = { rev: saved.rev, cols: place(cols, base.cols, past.cols, saved.cols), rows: place(rows, base.rows, past.rows, saved.rows) };
  return tidyTable(out, saved);
}

/** 어긋난 것들은 지금 모양 그대로 둔다 */
export function pinTable(t: Table, now: Table, keep: Iterable<Clash>): Table {
  let out = t;
  const fill = (row: Row): Row => {
    let r: Row = { id: row.id };
    for (const c of out.cols) r = withCell(r, c.id, own(row, c.id));
    return r;
  };
  for (const k of keep) {
    if (k.what === 'row') {
      const row = now.rows.find((r) => r.id === k.row);
      const rest = out.rows.filter((r) => r.id !== k.row);
      const rows = row ? [...rest, fill(row)] : rest;
      out = { ...out, rows: arrange(rows, weave(ids(out.rows), ids(now.rows), new Set(ids(rows)))) };
      continue;
    }
    const col = now.cols.find((c) => c.id === k.col);
    if (k.what === 'col') {
      const rest = out.cols.filter((c) => c.id !== k.col);
      const cols = col ? [...rest, col] : rest;
      const cells = byId(now.rows);
      out = {
        ...out,
        cols: arrange(cols, weave(ids(out.cols), ids(now.cols), new Set(ids(cols)))),
        rows: out.rows.map((r) => withCell(r, k.col, col ? own(cells.get(r.id) ?? r, k.col) : undefined)),
      };
    } else if (k.what === 'cell') {
      const row = now.rows.find((r) => r.id === k.row);
      if (row && out.cols.some((c) => c.id === k.col)) out = setCell(out, k.row, k.col, own(row, k.col));
    } else if (col) {
      out = { ...out, cols: out.cols.map((c) => (c.id === k.col ? patched(c, col, k) : c)) };
    }
  }
  return out;
}

function patched(c: Column, now: Column, k: Clash): Column {
  if (k.what === 'alias') {
    const { alias: _, ...rest } = c;
    return now.alias ? { ...rest, alias: now.alias } : rest;
  }
  if (k.what !== 'kind') return c;
  const name = now.kinds?.find((x) => x.id === k.kind)?.name;
  return name === undefined ? c : { ...c, kinds: c.kinds?.map((x) => (x.id === k.kind ? { ...x, name } : x)) };
}

/** 고르지 않은 것은 저장된 모양으로 되돌려, 저장할 것에서 뺀다 */
export function undecided(mine: Table, saved: Table, clashes: Iterable<Clash>): Table {
  let out = mine;
  for (const k of clashes) {
    if (k.what === 'row') out = { ...out, rows: out.rows.filter((r) => r.id !== k.row) };
    else if (k.what === 'col') out = { ...out, cols: out.cols.filter((c) => c.id !== k.col), rows: out.rows.map((r) => withCell(r, k.col, undefined)) };
    else if (k.what === 'cell') out = setCell(out, k.row, k.col, saved.rows.find((r) => r.id === k.row)?.[k.col]);
    else {
      const col = saved.cols.find((c) => c.id === k.col);
      if (col) out = { ...out, cols: out.cols.map((c) => (c.id === k.col ? patched(c, col, k) : c)) };
    }
  }
  return out;
}

/** 고른 쪽을 넣는다 */
export function settleClash(mine: Table, k: Clash, which: 'mine' | 'saved'): Table {
  if (which === 'mine') return mine;
  if (k.what === 'row') return { ...mine, rows: mine.rows.filter((r) => r.id !== k.row) };
  if (k.what === 'col') return { ...mine, cols: mine.cols.filter((c) => c.id !== k.col), rows: mine.rows.map((r) => withCell(r, k.col, undefined)) };
  if (k.what === 'cell') return setCell(mine, k.row, k.col, keepCellUps(mine.rows.find((r) => r.id === k.row)?.[k.col], k.saved));
  return {
    ...mine,
    cols: mine.cols.map((c): Column => {
      if (c.id !== k.col) return c;
      if (k.what === 'kind') return { ...c, kinds: c.kinds?.map((x) => (x.id === k.kind ? { ...x, name: k.saved } : x)) };
      const { alias: _, ...rest } = c;
      return k.saved ? { ...rest, alias: k.saved } : rest;
    }),
  };
}
