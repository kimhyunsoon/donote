import type { Page, PageName, Piece } from './page';

export type JobStatus = 'queued' | 'running' | 'done' | 'conflict' | 'failed' | 'cancelled' | 'reverted';

export type Names = Pick<Page, 'pages' | 'files' | 'users'>;

/** 바뀐 곳. 지운 것은 들어가지 않는다 */
export interface JobSpot {
  page: string;
  blocks: string[];
  rows: string[];
}

export interface Job {
  id: number;
  threadId: number;
  /** 글자만 */
  prompt: string;
  c: Piece[];
  names: Names;
  /** 요청한 페이지. 모든 페이지면 null 이고 everywhere, 지워졌으면 null 이다 */
  page: PageName | null;
  everywhere: boolean;
  /** 요청을 적은 블럭 */
  block: string | null;
  status: JobStatus;
  /** 지금 하는 일 */
  note: string | null;
  reply: string | null;
  refs: PageName[];
  changed: boolean;
  /** 그사이 고쳐서 그대로 둔 곳의 수 */
  kept: number;
  error: string | null;
  at: string | null;
  spots?: JobSpot[];
}

export function isActive(j: Job): boolean {
  return j.status === 'queued' || j.status === 'running';
}

/** 같은 글로 다시 세울 수 있는지 */
export function retryable(j: Job): boolean {
  return j.status === 'failed' || j.status === 'conflict' || j.status === 'cancelled';
}

/** 화면에 보이는 지금 하는 일 */
export function noteOf(j: Job): string {
  if (j.status === 'queued') return '앞선 요청을 기다리는 중';
  return j.note ?? '준비하는 중';
}

export function keptNote(j: Job): string {
  return j.kept > 0 ? `그사이 고친 ${j.kept}곳은 그대로 뒀어요.` : '';
}

const REVERT: Record<string, string> = {
  changed_later: '그 뒤에 같은 곳이 바뀌어서 되돌리지 못했어요.',
  file_gone: '되돌릴 내용의 파일이 지워져서 되돌리지 못했어요.',
  mismatch: '다른 곳에서 쓰고 있어서 되돌리지 못했어요.',
  nothing_to_revert: '이미 되돌렸거나 되돌릴 것이 없어요.',
};

export function revertError(code: string): string {
  return REVERT[code] ?? '지금은 되돌리지 못했어요. 잠시 뒤 다시 해 주세요.';
}

const SEND: Record<string, string> = {
  changed: '그사이 글이 바뀌었어요. 다시 보내 주세요.',
  busy: '이미 처리하고 있어요.',
  no_page: '요청한 페이지가 지워졌어요.',
  gone: '참조한 페이지나 파일이 지워졌어요.',
  prompt_required: '요청을 적어 주세요.',
  prompt_too_long: '요청이 너무 길어요. 나눠서 보내 주세요.',
  not_found: '요청 기록이 지워졌어요. 새 요청으로 보내 주세요.',
};

export function sendError(code: string): string {
  return SEND[code] ?? '요청을 보내지 못했어요. 잠시 뒤 다시 해 주세요.';
}
