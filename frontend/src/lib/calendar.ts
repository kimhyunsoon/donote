import { dayOf, monthOf, sameMonth, timeOf, type Month } from './dates';
import { kindOf, own, type Column, type Row, type Table } from './page';
import { plainCell, type Names } from './table-view';

/** 캘린더에 놓인 행 */
export interface Entry {
  row: Row;
  day: string;
  time: string | null;
  /** 첫 내용 칸의 첫 줄 */
  name: string;
  /** 첫 구분의 색. 없으면 4 */
  color: number;
  /** 첫 상태를 했는지 */
  done: boolean;
}

const GRAY = 4;

export function nameOfRow(t: Table, row: Row, names: Names): string {
  for (const c of t.cols) {
    if (c.t !== 'content') continue;
    const text = plainCell(c, own(row, c.id), names).trim().split('\n')[0];
    if (text) return text;
  }
  return '';
}

export function entriesOf(t: Table, rows: readonly Row[], date: Column, names: Names): { dated: Entry[]; undated: Entry[] } {
  const kind = t.cols.find((c) => c.t === 'kind');
  const check = t.cols.find((c) => c.t === 'check');
  const dated: Entry[] = [];
  const undated: Entry[] = [];
  for (const row of rows) {
    const at = own(row, date.id);
    const entry = {
      row,
      day: typeof at === 'string' ? dayOf(at) : '',
      time: typeof at === 'string' ? timeOf(at) : null,
      name: nameOfRow(t, row, names) || '이름 없음',
      color: (kind && kindOf(kind, own(row, kind.id))?.color) ?? GRAY,
      done: check !== undefined && own(row, check.id) === true,
    };
    (typeof at === 'string' ? dated : undated).push(entry);
  }
  // 시각이 없는 것은 그날의 앞에 둔다
  dated.sort((a, b) => {
    const [x, y] = [a.day + (a.time ?? ''), b.day + (b.time ?? '')];
    return x < y ? -1 : x > y ? 1 : 0;
  });
  return { dated, undated };
}

/** 처음 보일 달. 이 달에 없으면 다음에 오는 것, 그것도 없으면 마지막 것 */
export function firstMonth(entries: readonly Entry[], today: string): Month {
  const now = monthOf(today);
  if (entries.some((e) => sameMonth(monthOf(e.day), now))) return now;
  const next = entries.find((e) => e.day >= today) ?? entries.at(-1);
  return next ? monthOf(next.day) : now;
}

/** 날짜만 바꾸고 시각은 그대로 둔다 */
export function moved(at: string | undefined, day: string): string {
  const time = at === undefined ? null : timeOf(at);
  return time ? `${day}T${time}` : day;
}

export function groupByDay(entries: readonly Entry[]): Map<string, Entry[]> {
  const out = new Map<string, Entry[]>();
  for (const e of entries) {
    const list = out.get(e.day);
    if (list) list.push(e);
    else out.set(e.day, [e]);
  }
  return out;
}
