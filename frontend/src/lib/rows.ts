import { cellOf, type CellValue, type Column, type Row } from './doc';

export interface Sort {
  key: string;
  desc: boolean;
}

/** 열마다 하나. select 와 multi 는 고른 값 중 하나, check 는 예/아니오, 나머지는 들어 있는 글자 */
export type Filters = Record<string, string[]>;

function text(v: CellValue | undefined): string {
  if (v === undefined) return '';
  return Array.isArray(v) ? v.join(' ') : String(v);
}

function matches(row: Row, c: Column, wanted: string[]): boolean {
  const v = cellOf(row, c.key);
  if (c.type === 'select') return typeof v === 'string' && wanted.includes(v);
  if (c.type === 'multi') return Array.isArray(v) && v.some((o) => wanted.includes(o));
  if (c.type === 'check') return wanted.includes(v === true ? '예' : '아니오');
  return wanted.every((w) => text(v).toLowerCase().includes(w.trim().toLowerCase()));
}

export function isActive(wanted: string[] | undefined): wanted is string[] {
  return wanted !== undefined && wanted.some((w) => w.trim() !== '');
}

function compare(a: CellValue | undefined, b: CellValue | undefined, c: Column): number {
  if (c.type === 'number') return Number(a) - Number(b);
  if (c.type === 'check') return Number(a === true) - Number(b === true);
  if (c.type === 'select') return (c.options ?? []).indexOf(text(a)) - (c.options ?? []).indexOf(text(b));
  return text(a).localeCompare(text(b), 'ko', { numeric: true });
}

export function arrange(rows: Row[], columns: Column[], sort: Sort | null, filters: Filters): Row[] {
  const active = columns.filter((c) => isActive(filters[c.key]));
  const out = rows.filter((r) => active.every((c) => matches(r, c, filters[c.key] ?? [])));
  const by = sort && columns.find((c) => c.key === sort.key);
  if (!sort || !by) return out;
  return out.sort((x, y) => {
    const a = cellOf(x, by.key);
    const b = cellOf(y, by.key);
    // 빈 칸은 어느 쪽으로 정렬해도 뒤에 둔다. 체크는 빈 칸이 꺼짐이다
    if (by.type !== 'check' && (a === undefined || b === undefined)) {
      return Number(a === undefined) - Number(b === undefined);
    }
    return compare(a, b, by) * (sort.desc ? -1 : 1);
  });
}
