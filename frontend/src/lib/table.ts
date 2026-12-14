import { longest } from './merge';
import type { ColumnType } from './columns';
import { own, type CellValue, type Column, type Piece, type Row, type Table } from './page';
import { settled } from './pieces';

/** 표 하나의 칸 */
export interface CellAt {
  table: string;
  row: string;
  col: string;
}

/** 칸이 가진 새 페이지의 이름 */
export interface PageHead {
  title: string;
  icon: string | null;
}

export type TableOp = { table: string; pages?: Record<string, PageHead> } & (
  | { op: 'cell'; row: string; col: string; t: ColumnType; was: CellValue | null; value: CellValue | null }
  | { op: 'row_insert'; after: string | null; row: Row; types: Record<string, ColumnType> }
  | { op: 'row_remove'; id: string; was: Row }
  | { op: 'row_move'; id: string; after: string | null }
  | { op: 'col_insert'; after: string | null; col: Column; cells: Record<string, CellValue> }
  | { op: 'col_set'; was: Column; col: Column }
  | { op: 'col_remove'; id: string; was: Column; cells: Record<string, CellValue> }
  | { op: 'col_move'; id: string; after: string | null }
);

/** 칸 값 속 칸이 가진 페이지 */
export function childrenOf(v: CellValue | null | undefined): string[] {
  return Array.isArray(v) ? v.flatMap((p) => (typeof p !== 'string' && 'child' in p ? [p.child] : [])) : [];
}

/** 표가 가진 페이지 */
export function childrenIn(t: Table): string[] {
  return t.rows.flatMap((r) => t.cols.flatMap((c) => childrenOf(own(r, c.id))));
}

/** 연산이 새로 놓는 칸의 페이지. 지우는 값(was)은 보지 않는다 */
export function opChildren(o: TableOp): string[] {
  if (o.op === 'cell') return childrenOf(o.value);
  if (o.op === 'row_insert') return Object.values(o.row).flatMap((v) => childrenOf(v as CellValue));
  if (o.op === 'col_insert') return Object.values(o.cells).flatMap(childrenOf);
  return [];
}

/** 저장하는 값. 빈 칸이면 null */
export function bareCell(v: CellValue | undefined): CellValue | null {
  if (v === undefined || v === false) return null;
  if (!Array.isArray(v)) return v;
  const c = settled(v);
  return c.length === 0 ? null : c;
}

/** 저장할 값이 같으면 같은 글자. 빈 칸은 빈 글 */
export function cellKey(v: CellValue | undefined): string {
  const bare = bareCell(v);
  return bare === null ? '' : JSON.stringify(bare);
}

export function colKey(c: Column): string {
  return JSON.stringify([c.t, c.name, c.alias ?? '', (c.kinds ?? []).map((k) => [k.id, k.name, k.color])]);
}

/** 저장하는 모양의 열 */
export function bareCol(c: Column): Column {
  const out: Column = { id: c.id, t: c.t, name: c.name };
  if (c.alias) out.alias = c.alias;
  if (c.t === 'kind') out.kinds = (c.kinds ?? []).map((k) => ({ id: k.id, name: k.name, color: k.color }));
  return out;
}

export function cellOf(t: Table, row: string, col: string): CellValue | undefined {
  const r = t.rows.find((x) => x.id === row);
  return r && own(r, col);
}

/** 빈 칸은 키째 뺀다 */
export function withCell(row: Row, col: string, v: CellValue | undefined): Row {
  if (v === undefined || v === false || (Array.isArray(v) && v.length === 0)) {
    if (!Object.hasOwn(row, col)) return row;
    const { [col]: _, ...rest } = row;
    return rest as Row;
  }
  return { ...row, [col]: v };
}

export function setCell(t: Table, row: string, col: string, v: CellValue | undefined): Table {
  return { ...t, rows: t.rows.map((r) => (r.id === row ? withCell(r, col, v) : r)) };
}

/** 올리는 중인 것 */
export function upsIn(t: Table): string[] {
  return t.rows.flatMap((r) => Object.values(r).flatMap((v) => (Array.isArray(v) ? cellUps(v) : [])));
}

export function cellUps(v: CellValue | undefined): string[] {
  return Array.isArray(v) ? v.flatMap((p) => (typeof p !== 'string' && 'up' in p ? [p.up] : [])) : [];
}

/** 내용 칸의 글을 모두 바꾼다. 바뀐 것이 없으면 같은 표를 준다 */
export function mapContent(t: Table, change: (c: Piece[]) => Piece[]): Table {
  let touched = false;
  const rows = t.rows.map((r) => {
    let out = r;
    for (const c of t.cols) {
      const v = c.t === 'content' ? own(r, c.id) : undefined;
      if (!Array.isArray(v)) continue;
      const next = change(v);
      if (next === v) continue;
      out = withCell(out, c.id, next);
      touched = true;
    }
    return out;
  });
  return touched ? { ...t, rows } : t;
}

const bareRow = (r: Row, cols: readonly Column[]): Row => {
  const out: Row = { id: r.id };
  for (const c of cols) {
    const v = bareCell(own(r, c.id));
    if (v !== null) out[c.id] = v;
  }
  return out;
};

/** 이 열에 있을 수 있는 값인지 */
export function fits(c: Column, v: CellValue | undefined): boolean {
  if (v === undefined) return true;
  if (c.t === 'money') return typeof v === 'number';
  if (c.t === 'check') return typeof v === 'boolean';
  if (c.t === 'content') return Array.isArray(v);
  return typeof v === 'string' && (c.t === 'datetime' || (c.kinds ?? []).some((k) => k.id === v));
}

/** from 을 to 로 바꾸는 연산. 앞에서부터 어디서 잘라도 그만큼 적용된다 */
export function diffTable(table: string, from: Table, to: Table): TableOp[] {
  const ops: TableOp[] = [];
  if (from === to) return ops;
  let now = from;
  const add = (op: TableOp): void => {
    ops.push(op);
    now = step(now, op);
  };
  const cellsOf = (col: string, rows: readonly Row[]): Record<string, CellValue> => {
    const out: Record<string, CellValue> = {};
    for (const r of rows) {
      const v = bareCell(own(r, col));
      if (v !== null) out[r.id] = v;
    }
    return out;
  };
  const drop = (c: Column): void => add({ table, op: 'col_remove', id: c.id, was: bareCol(c), cells: cellsOf(c.id, now.rows) });

  const wanted = new Map(to.cols.map((c) => [c.id, c]));
  const gone = from.cols.filter((c) => !wanted.has(c.id));
  // 열이 하나도 없는 때가 없게 한다
  const fresh = new Set(to.cols.map((c) => c.name));
  const last = gone.length < from.cols.length ? undefined : (gone.findLast((c) => !fresh.has(c.name)) ?? gone.at(-1));
  for (const c of gone) if (c !== last) drop(c);
  const there = new Map(from.rows.map((r) => [r.id, r]));
  const both = to.rows.filter((r) => there.has(r.id));
  let prev: string | null = null;
  const colAt = new Map(now.cols.map((c, i) => [c.id, i]));
  const stay = longest(to.cols.flatMap((c) => colAt.get(c.id) ?? []));
  const insert = (c: Column): void => add({ table, op: 'col_insert', after: prev, col: bareCol(c), cells: cellsOf(c.id, both) });
  // 남겨 둔 열과 이름이 같은 열은 그 열을 지운 뒤에 넣는다
  const later = (c: Column): boolean => last !== undefined && c.name === last.name;
  for (const c of to.cols) {
    if (later(c)) continue;
    if (!colAt.has(c.id)) insert(c);
    else if (!stay.has(colAt.get(c.id) as number)) add({ table, op: 'col_move', id: c.id, after: prev });
    prev = c.id;
  }
  if (last) {
    drop(last);
    prev = null;
    for (const c of to.cols) {
      if (later(c)) insert(c);
      prev = c.id;
    }
  }
  for (const c of to.cols) {
    const old = now.cols.find((x) => x.id === c.id) as Column;
    if (colKey(old) !== colKey(c)) add({ table, op: 'col_set', was: bareCol(old), col: bareCol(c) });
  }

  const kept = new Set(to.rows.map((r) => r.id));
  for (const r of from.rows) {
    if (kept.has(r.id)) continue;
    const was = now.rows.find((x) => x.id === r.id) as Row;
    add({ table, op: 'row_remove', id: r.id, was: bareRow(was, now.cols) });
  }
  prev = null;
  const rowAt = new Map(now.rows.map((r, i) => [r.id, i]));
  const still = longest(to.rows.flatMap((r) => rowAt.get(r.id) ?? []));
  for (const r of to.rows) {
    if (!rowAt.has(r.id)) {
      const row = bareRow(r, to.cols);
      const types = Object.fromEntries(to.cols.filter((c) => Object.hasOwn(row, c.id)).map((c) => [c.id, c.t]));
      add({ table, op: 'row_insert', after: prev, row, types });
    } else if (!still.has(rowAt.get(r.id) as number)) add({ table, op: 'row_move', id: r.id, after: prev });
    prev = r.id;
  }
  const mid = new Map(now.rows.map((r) => [r.id, r]));
  for (const r of to.rows) {
    const old = mid.get(r.id) as Row;
    if (old === r) continue;
    for (const c of to.cols) {
      const [a, b] = [own(old, c.id), own(r, c.id)];
      if (a === b || cellKey(a) === cellKey(b)) continue;
      ops.push({ table, op: 'cell', row: r.id, col: c.id, t: c.t, was: bareCell(a), value: bareCell(b) });
    }
  }
  return ops;
}

function put<T extends { id: string }>(list: readonly T[], item: T, after: string | null): T[] {
  const out = list.filter((x) => x.id !== item.id);
  out.splice(after === null ? 0 : out.findIndex((x) => x.id === after) + 1, 0, item);
  return out;
}

/** 서버가 하는 것과 같게 */
function step(t: Table, o: TableOp): Table {
  switch (o.op) {
    case 'cell':
      return setCell(t, o.row, o.col, o.value ?? undefined);
    case 'row_insert':
      return { ...t, rows: put(t.rows, o.row, o.after) };
    case 'row_remove':
      return { ...t, rows: t.rows.filter((r) => r.id !== o.id) };
    case 'row_move': {
      const r = t.rows.find((x) => x.id === o.id);
      return r ? { ...t, rows: put(t.rows, r, o.after) } : t;
    }
    case 'col_insert':
      return { ...t, cols: put(t.cols, o.col, o.after), rows: t.rows.map((r) => withCell(r, o.col.id, own(o.cells, r.id))) };
    case 'col_set':
      return {
        ...t,
        cols: t.cols.map((c) => (c.id === o.col.id ? o.col : c)),
        rows: o.col.t === 'kind' ? t.rows.map((r) => (fits(o.col, own(r, o.col.id)) ? r : withCell(r, o.col.id, undefined))) : t.rows,
      };
    case 'col_remove':
      return { ...t, cols: t.cols.filter((c) => c.id !== o.id), rows: t.rows.map((r) => withCell(r, o.id, undefined)) };
    case 'col_move': {
      const c = t.cols.find((x) => x.id === o.id);
      return c ? { ...t, cols: put(t.cols, c, o.after) } : t;
    }
  }
}

/** 저장된 연산을 적용한 모양. rev 는 서버가 준 해시다 */
export function appliedTable(t: Table, ops: readonly TableOp[], rev: string): Table {
  return { ...ops.reduce(step, t), rev };
}

export function sameTable(a: Table, b: Table): boolean {
  if (a === b) return true;
  const ups = (t: Table): string => upsIn(t).join(' ');
  return diffTable('', a, b).length === 0 && ups(a) === ups(b);
}
