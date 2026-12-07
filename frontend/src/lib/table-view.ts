import { users } from '../stores/users.svelte';
import { ids, weave } from './merge';
import { labelOf, own, piecesOf, titleOf, type CellValue, type Column, type Page, type Row, type Table } from './page';

/** 이 기기에서 표를 보는 법. 문서에는 저장하지 않는다 */
export interface TableLook {
  sort: { col: string; dir: 'asc' | 'desc' } | null;
  /** 열마다 보일 값. 비었으면 모두 */
  filters: Record<string, string[]>;
  /** 캘린더에서 날짜로 보는 열 */
  date: string | null;
}

export const PLAIN: TableLook = { sort: null, filters: {}, date: null };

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
  return t.cols.filter((c) => c.t === 'check' || c.t === 'kind');
}

/** 고른 값 가운데 아직 있는 것 */
export function chosen(c: Column, look: TableLook): string[] {
  const all = choicesOf(c).map((x) => x.id);
  return (own(look.filters, c.id) ?? []).filter((id) => all.includes(id));
}

export function isFiltered(t: Table, look: TableLook): boolean {
  return filterCols(t).some((c) => chosen(c, look).length > 0);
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
  const filters = filterCols(t).flatMap((c) => {
    const want = chosen(c, look);
    return want.length > 0 ? [{ c, want }] : [];
  });
  const rows = filters.length === 0 ? t.rows : t.rows.filter((r) => pinned.has(r.id) || filters.every((f) => f.want.includes(choiceOf(f.c, own(r, f.c.id)))));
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
