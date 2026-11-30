import type { Kind } from './tree';

export interface FileMeta {
  name: string;
  mime: string;
  size: number;
}

interface Base {
  path: string;
  title: string;
  /** 내용 해시 */
  rev: string;
  files: Record<string, FileMeta>;
}

export type ColumnType = 'text' | 'number' | 'select' | 'multi' | 'date' | 'check' | 'url' | 'file' | 'doc';

export interface Column {
  key: string;
  label: string;
  type: ColumnType;
  unit?: string;
  options?: string[];
}

export type View = { name: string; kind: 'table' } | { name: string; kind: 'calendar'; date: string };

export type CellValue = string | number | boolean | string[];

export interface Row {
  id: string;
  [key: string]: CellValue;
}

export interface TableData {
  title: string;
  columns: Column[];
  views?: View[];
  rows: Row[];
}

export interface EventItem {
  id: string;
  title: string;
  start: string;
  end?: string;
  place?: string;
  memo?: string;
  status?: '예정' | '완료' | '취소';
  done?: boolean;
}

export interface CalData {
  title: string;
  events: EventItem[];
}

export type MdDoc = Base & { kind: 'md'; text: string };
/** 형식이 어긋나 열 수 없는 문서는 data 가 null 이다 */
export type TableDoc = Base & { kind: 'table'; data: TableData | null };
export type CalDoc = Base & { kind: 'cal'; data: CalData | null };
export type Doc = MdDoc | TableDoc | CalDoc;

/** 캘린더 전체에 모인 일정. 표의 행이면 날짜가 온 열의 이름이 있다 */
export interface GatheredEvent extends EventItem {
  path: string;
  doc: string;
  column?: string;
}

export interface SearchHit {
  path: string;
  kind: Kind;
  title: string;
  snippet: string | null;
}

/** 상속된 이름을 값으로 읽지 않는다 */
export function cellOf(row: Row, key: string): CellValue | undefined {
  return Object.hasOwn(row, key) ? row[key] : undefined;
}

export function sizeLabel(bytes: number): string {
  if (bytes < 1024) return `${bytes}B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)}KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)}MB`;
}
