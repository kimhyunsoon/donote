import { EVENT_STATUSES, cellOf, type Column, type Row } from './doc';

/** 일정의 값을 표의 칸처럼 보일 때의 열 */
export const EVENT_COLUMNS: Column[] = [
  { key: 'title', label: '제목', type: 'text' },
  { key: 'start', label: '시작', type: 'date' },
  { key: 'end', label: '끝나는 때', type: 'date' },
  { key: 'place', label: '장소', type: 'text' },
  { key: 'memo', label: '메모', type: 'text' },
  { key: 'status', label: '상태', type: 'select', options: [...EVENT_STATUSES] },
  { key: 'done', label: '끝', type: 'check' },
];

/** 이름(첫 열) 말고 짧게 보일 열. 첫 선택 열이 먼저다 */
export function briefColumns(columns: Column[], count: number): Column[] {
  const rest = columns.slice(1);
  const status = rest.find((c) => c.type === 'select');
  const short = rest.filter((c) => c !== status && ['number', 'date', 'text', 'multi', 'select', 'check'].includes(c.type));
  return [...(status ? [status] : []), ...short].slice(0, count);
}

export function itemName(columns: Column[], row: Row): string {
  const first = columns[0];
  const v = first && cellOf(row, first.key);
  return v === undefined || typeof v === 'boolean' ? '이름 없음' : String(v);
}
