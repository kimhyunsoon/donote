import type { Column, FileMeta, Row } from './doc';
import type { Kind } from './tree';

export type JobStatus = 'queued' | 'running' | 'done' | 'conflict' | 'failed' | 'cancelled' | 'reverted';

/** 진행 화면에 보이는 문구. 서버가 정해 둔 것만 온다 */
export interface JobEvent {
  seq: number;
  kind: string;
  text: string;
}

/** 답변과 관련 있는 문서. 표와 일정이면 관련 있는 항목의 id */
export interface DocRef {
  path: string;
  rowIds: string[];
}

export interface Job {
  id: number;
  threadId: number;
  prompt: string;
  scopePath: string | null;
  status: JobStatus;
  reply: string | null;
  refs: DocRef[];
  /** 답변이 가리키는 파일 */
  files: Record<string, FileMeta>;
  /** 문서를 바꿨는지 */
  changed: boolean;
  error: string | null;
  events?: JobEvent[];
}

export interface Thread {
  id: number;
  title: string;
  /** 끝나지 않은 작업의 번호 */
  active: number[];
}

export interface ChangedLine {
  op: 'same' | 'add' | 'remove';
  text: string;
}

export interface ChangedItem {
  op: 'add' | 'change' | 'remove';
  before?: Row;
  after?: Row;
}

export interface ChangedDoc {
  path: string;
  kind: Kind;
  title: string;
  titleBefore?: string;
  change: 'added' | 'removed' | 'changed' | 'moved';
  lines?: ChangedLine[][];
  items?: ChangedItem[];
  columns?: Column[];
  columnsChanged?: boolean;
  viewsChanged?: boolean;
  reordered?: boolean;
  /** 보여 주지 않은 수 */
  more?: number;
}

export interface Changes {
  docs: ChangedDoc[];
  files: Record<string, FileMeta>;
}

export function isActive(job: Job): boolean {
  return job.status === 'queued' || job.status === 'running';
}

/** 지금 하는 일 한 줄 */
export function nowDoing(job: Job): string {
  if (job.status === 'queued') return '차례를 기다리는 중';
  return job.events?.at(-1)?.text ?? '준비하는 중';
}
