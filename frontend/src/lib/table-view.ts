import { users } from '../stores/users.svelte';
import { addDays, addMonths, dateLabel, dayOf, firstDay, monthOf, today, weekdayOf } from './dates';
import { ids, weave } from './merge';
import { labelOf, money, own, piecesOf, titleOf, type CellValue, type Column, type Page, type Row, type Table } from './page';

/** 이 기기에서 표를 보는 법. 문서에는 저장하지 않는다 */
export interface TableLook {
  sort: { col: string; dir: 'asc' | 'desc' } | null;
  /** 열마다 보일 값. 비었으면 모두 */
  filters: Record<string, string[]>;
  /** 숫자와 일시 열마다 보일 범위 */
  ranges: Record<string, Range>;
  /** 캘린더에서 날짜로 보는 열 */
  date: string | null;
}

export const PLAIN: TableLook = { sort: null, filters: {}, ranges: {}, date: null };

/** 숫자와 일시 열의 필터 조건. 오늘, 이번 주 같은 것은 볼 때의 날짜로 정한다 */
export type RangeOp = 'eq' | 'gte' | 'lte' | 'gt' | 'lt' | 'between' | 'empty' | 'filled' | 'today' | 'week' | 'month' | 'lastmonth' | 'year';

/** a, b 는 숫자 열이면 수, 일시 열이면 `2026-12-01` 꼴의 날짜 */
export interface Range {
  op: RangeOp;
  a?: number | string;
  b?: number | string;
}

/** 값을 하나 받는 조건 */
const ONE: readonly RangeOp[] = ['eq', 'gte', 'lte', 'gt', 'lt'];
const NUMBER_OPS: readonly RangeOp[] = ['eq', 'gte', 'lte', 'gt', 'lt', 'between', 'empty', 'filled'];
const DATE_OPS: readonly RangeOp[] = ['today', 'week', 'month', 'lastmonth', 'year', 'eq', 'gte', 'lte', 'gt', 'lt', 'between', 'empty', 'filled'];

const NUMBER_LABELS: Partial<Record<RangeOp, string>> = { eq: '같음', gte: '이상', lte: '이하', gt: '초과', lt: '미만', between: '사이' };
const DATE_LABELS: Partial<Record<RangeOp, string>> = {
  eq: '같은 날', gte: '이날부터', lte: '이날까지', gt: '다음 날부터', lt: '전날까지', between: '기간',
  today: '오늘', week: '이번 주', month: '이번 달', lastmonth: '지난 달', year: '올해',
};

export function isRangeCol(c: Column): boolean {
  return c.t === 'money' || c.t === 'datetime';
}

export function rangeOps(c: Column): readonly RangeOp[] {
  return c.t === 'datetime' ? DATE_OPS : NUMBER_OPS;
}

export function opLabel(c: Column, op: RangeOp): string {
  if (op === 'empty') return '비어 있음';
  if (op === 'filled') return '값 있음';
  return (c.t === 'datetime' ? DATE_LABELS[op] : NUMBER_LABELS[op]) ?? '';
}

/** 값을 몇 개 받는 조건인지 */
export function valuesOf(op: RangeOp): 0 | 1 | 2 {
  return op === 'between' ? 2 : ONE.includes(op) ? 1 : 0;
}

function isValue(c: Column, v: unknown): v is number | string {
  return c.t === 'datetime' ? typeof v === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(v) : typeof v === 'number' && Number.isFinite(v);
}

/** 이 열에 건 범위. 값을 다 넣지 않은 조건은 걸리지 않은 것이다 */
export function rangeOf(c: Column, look: TableLook): Range | null {
  if (!isRangeCol(c)) return null;
  const r = own(look.ranges, c.id);
  if (!r || !rangeOps(c).includes(r.op)) return null;
  const n = valuesOf(r.op);
  if (n >= 1 && !isValue(c, r.a)) return null;
  if (n === 2 && !isValue(c, r.b)) return null;
  return r;
}

function shown(c: Column, v: number | string | undefined): string {
  if (v === undefined) return '';
  return typeof v === 'number' ? money(v) : dateLabel(v);
}

/** 화면에 보일 조건. 예: 1,000 이상, 26년12월01일부터 */
export function rangeLabel(c: Column, r: Range): string {
  const n = valuesOf(r.op);
  if (n === 0) return opLabel(c, r.op);
  const [lo, hi] = ordered(r.a, r.b);
  if (n === 2) return `${shown(c, lo)} ~ ${shown(c, hi)}`;
  const a = shown(c, r.a);
  if (c.t !== 'datetime') return `${a} ${opLabel(c, r.op)}`;
  const tail: Partial<Record<RangeOp, string>> = { eq: '', gte: '부터', lte: '까지', gt: ' 다음부터', lt: ' 전까지' };
  return `${a}${tail[r.op] ?? ''}`;
}

function ordered<T extends number | string | undefined>(a: T, b: T): [T, T] {
  return a !== undefined && b !== undefined && a > b ? [b, a] : [a, b];
}

/** 날짜 조건이 보는 날의 범위. 끝 날도 들어간다 */
function span(op: RangeOp, day: string): [string, string] | null {
  if (op === 'today') return [day, day];
  if (op === 'week') {
    const start = addDays(day, -weekdayOf(day));
    return [start, addDays(start, 6)];
  }
  if (op === 'month' || op === 'lastmonth') {
    const m = op === 'month' ? monthOf(day) : addMonths(monthOf(day), -1);
    return [firstDay(m), addDays(firstDay(addMonths(m, 1)), -1)];
  }
  if (op === 'year') return [`${day.slice(0, 4)}-01-01`, `${day.slice(0, 4)}-12-31`];
  return null;
}

/** 범위에 드는 값인지. 빈 칸은 비어 있음에만 든다 */
function inRange(c: Column, r: Range, v: CellValue | undefined, day: string): boolean {
  const key = c.t === 'datetime' ? (typeof v === 'string' ? dayOf(v) : null) : typeof v === 'number' ? v : null;
  if (r.op === 'empty') return key === null;
  if (key === null) return false;
  if (r.op === 'filled') return true;
  const near = span(r.op, day);
  if (near) return key >= near[0] && key <= near[1];
  const a = r.a as number | string;
  if (r.op === 'between') {
    const [lo, hi] = ordered(a, r.b as number | string);
    return key >= lo && key <= hi;
  }
  if (r.op === 'eq') return key === a;
  if (r.op === 'gte') return key >= a;
  if (r.op === 'lte') return key <= a;
  if (r.op === 'gt') return key > a;
  return key < a;
}

/** 열에 건 필터의 수. 구분과 상태는 고른 값의 수이고 범위는 하나다 */
export function filterCount(c: Column, look: TableLook): number {
  return isRangeCol(c) ? (rangeOf(c, look) ? 1 : 0) : chosen(c, look).length;
}

export type Names = Pick<Page, 'pages' | 'files' | 'users'>;

/** 필터에서 고르는 값 */
export interface Choice {
  id: string;
  label: string;
  color?: number;
}

/** 값이 없는 구분 */
const NONE = '';

export function choicesOf(c: Column): Choice[] {
  if (c.t === 'check') return [{ id: 'off', label: '안 함' }, { id: 'on', label: '함' }];
  return [...(c.kinds ?? []).map((k) => ({ id: k.id, label: k.name, color: k.color })), { id: NONE, label: `${labelOf(c)} 없음` }];
}

function choiceOf(c: Column, v: CellValue | undefined): string {
  if (c.t === 'check') return v === true ? 'on' : 'off';
  return typeof v === 'string' ? v : NONE;
}

export function filterCols(t: Table): Column[] {
  return t.cols.filter((c) => c.t !== 'content');
}

/** 고른 값 가운데 아직 있는 것 */
export function chosen(c: Column, look: TableLook): string[] {
  if (isRangeCol(c)) return [];
  const all = choicesOf(c).map((x) => x.id);
  return (own(look.filters, c.id) ?? []).filter((id) => all.includes(id));
}

export function isFiltered(t: Table, look: TableLook): boolean {
  return filterCols(t).some((c) => filterCount(c, look) > 0);
}

/** 필터를 걸어 둔 채 넣은 행이 바로 보이게 하는 값 */
export function filteredCells(t: Table, look: TableLook): Record<string, CellValue> {
  const out: Record<string, CellValue> = {};
  for (const c of filterCols(t)) {
    const only = chosen(c, look);
    if (only.length !== 1 || only[0] === NONE || only[0] === 'off') continue;
    out[c.id] = c.t === 'check' ? true : (only[0] as string);
  }
  return out;
}

export function plainCell(c: Column, v: CellValue | undefined, names: Names): string {
  return piecesOf(v)
    .map((p) => {
      if (typeof p === 'string') return p;
      if ('s' in p) return p.s;
      if ('page' in p) return titleOf(own(names.pages, p.page) ?? { title: '' });
      if ('child' in p) return titleOf(own(names.pages, p.child) ?? { title: '' });
      if ('file' in p) return own(names.files, p.file)?.name ?? '';
      if ('user' in p) return `@${users.name(names.users, p.user) ?? ''}`;
      return 'remind' in p ? p.remind.replace('T', ' ') : '';
    })
    .join('');
}

const compareText = new Intl.Collator('ko', { numeric: true }).compare;

/** 빈 칸은 어느 쪽으로 정렬해도 뒤에 있다 */
function sorted(rows: readonly Row[], c: Column, dir: 'asc' | 'desc', names: Names): Row[] {
  const sign = dir === 'asc' ? 1 : -1;
  const order = new Map((c.kinds ?? []).map((k, i) => [k.id, i]));
  const keys = new Map<string, string | number | null>();
  for (const r of rows) {
    const v = own(r, c.id);
    let key: string | number | null = null;
    if (c.t === 'check') key = v === true ? 1 : 0;
    else if (c.t === 'money') key = typeof v === 'number' ? v : null;
    else if (c.t === 'kind') key = typeof v === 'string' ? (order.get(v) ?? null) : null;
    else if (c.t === 'datetime') key = typeof v === 'string' ? v : null;
    else key = plainCell(c, v, names).trim() || null;
    keys.set(r.id, key);
  }
  return [...rows].sort((a, b) => {
    const [x, y] = [keys.get(a.id) ?? null, keys.get(b.id) ?? null];
    if (x === null || y === null) return x === y ? 0 : x === null ? 1 : -1;
    if (typeof x === 'number' && typeof y === 'number') return (x - y) * sign;
    // 날짜는 글자 순서가 시간 순서다
    const n = c.t === 'datetime' ? (x < y ? -1 : x > y ? 1 : 0) : compareText(String(x), String(y));
    return n * sign;
  });
}

/** 화면에 보이는 행. pinned 는 필터에 걸려도 보인다 */
export function shownRows(t: Table, look: TableLook, names: Names, pinned: ReadonlySet<string> = new Set()): Row[] {
  const day = today();
  const filters = filterCols(t).flatMap((c): ((r: Row) => boolean)[] => {
    const range = rangeOf(c, look);
    if (range) return [(r) => inRange(c, range, own(r, c.id), day)];
    const want = chosen(c, look);
    return want.length > 0 ? [(r) => want.includes(choiceOf(c, own(r, c.id)))] : [];
  });
  const rows = filters.length === 0 ? t.rows : t.rows.filter((r) => pinned.has(r.id) || filters.every((f) => f(r)));
  const by = look.sort && t.cols.find((c) => c.id === look.sort?.col);
  return by && look.sort ? sorted(rows, by, look.sort.dir, names) : rows;
}

/** 고치는 동안의 순서. 그사이 들어온 행은 원래 이웃 곁에 둔다 */
export function frozenRows(t: Table, order: readonly string[], known: ReadonlySet<string>): Row[] {
  const all = new Map(t.rows.map((r) => [r.id, r]));
  const wanted = new Set([...order.filter((id) => all.has(id)), ...ids(t.rows).filter((id) => !known.has(id))]);
  return weave(order.filter((id) => all.has(id)), ids(t.rows), wanted).flatMap((id) => all.get(id) ?? []);
}

/** 캘린더에서 날짜로 보는 열. 고른 열이 없으면 첫 일시 열 */
export function dateColOf(t: Table, look: TableLook): Column | undefined {
  const all = t.cols.filter((c) => c.t === 'datetime');
  return all.find((c) => c.id === look.date) ?? all[0];
}
