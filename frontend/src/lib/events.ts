import { cellOf, type EventItem, type GatheredEvent, type Row, type TableData } from './doc';
import { addDays, dayOf, timeOf } from './dates';

/** 달력에 놓는 일정 하나. 문서의 일정, 표의 행, 전체 캘린더가 모두 이 모양으로 들어온다 */
export interface CalEntry extends EventItem {
  /** 한 달력 안에서 겹치지 않는 값 */
  key: string;
  path: string;
  /** 이 일정을 읽은 문서의 내용 해시 */
  rev: string;
  doc?: string;
  column?: string;
  row?: Row;
}

export function fromDoc(path: string, rev: string, events: EventItem[]): CalEntry[] {
  return events.map((e) => ({ ...e, key: e.id, path, rev }));
}

export function fromGathered(events: GatheredEvent[]): CalEntry[] {
  return events.map((e) => ({ ...e, key: `${e.path}#${e.id}#${e.column ?? ''}` }));
}

export function nameOf(data: TableData, row: Row): string {
  const first = data.columns[0];
  const v = first && cellOf(row, first.key);
  return v === undefined || typeof v === 'boolean' ? '이름 없음' : String(v);
}

export function fromRows(path: string, rev: string, data: TableData, dateKey: string): CalEntry[] {
  return data.rows.flatMap((row) => {
    const start = cellOf(row, dateKey);
    if (typeof start !== 'string') return [];
    return [{ key: row.id, id: row.id, title: nameOf(data, row), start, path, rev, row }];
  });
}

/** 종일이 먼저, 그다음 시각순 */
export function compareEntries(a: CalEntry, b: CalEntry): number {
  return (timeOf(a.start) ?? '').localeCompare(timeOf(b.start) ?? '') || a.title.localeCompare(b.title, 'ko');
}

/** 날마다 걸린 일정. 여러 날이면 모든 날에 들어간다 */
export function byDay(entries: CalEntry[], from: string, to: string): Map<string, CalEntry[]> {
  const out = new Map<string, CalEntry[]>();
  for (const e of entries) {
    const start = dayOf(e.start);
    const end = dayOf(e.end ?? e.start);
    for (let d = start < from ? from : start; d <= end && d <= to; d = addDays(d, 1)) {
      const list = out.get(d);
      if (list) list.push(e);
      else out.set(d, [e]);
    }
  }
  for (const list of out.values()) list.sort(compareEntries);
  return out;
}

export function isOver(e: EventItem): boolean {
  return e.done === true || e.status === '완료' || e.status === '취소';
}
