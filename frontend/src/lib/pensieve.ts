import type { Block } from './page';

// Pensieve 는 외부 AI 가 쓰는 기억이다. 화면은 열람만 하고, 서버의 코드 값을 한글로 보인다

/** 연결한 AI 에게 Pensieve 처음 설정을 부탁하는 첫 문장 */
export const SETUP_ASK = 'Pensieve 처음 설정을 도와줘';

export const KINDS = ['rule', 'case', 'alert', 'project', 'tech', 'chore'] as const;
export type MemoryKind = (typeof KINDS)[number];

export const KIND_LABEL: Record<MemoryKind, string> = {
  rule: '규칙',
  case: '사례',
  alert: '경보',
  project: '프로젝트',
  tech: '기술',
  chore: '할 일 후보',
};

/** 종류마다 태그 색 */
export const KIND_COLOR: Record<MemoryKind, number> = { rule: 4, case: 6, alert: 1, project: 8, tech: 10, chore: 12 };

const SUBTYPE_LABEL: Record<string, string> = {
  must: '반드시',
  default: '기본',
  fix: '문제 해결',
  howto: '방법',
  decision: '결정',
  open: '열림',
  closed: '닫힘',
  stack: '스택',
  login: '로그인',
  secret: '비밀 관리',
  integration: '외부 연동',
  pattern: '패턴',
};

const AREA_LABEL: Record<string, string> = { dev: '개발', ops: '운영', tools: '도구', work: '업무', life: '생활' };

export type MemoryStatus = 'valid' | 'overdue' | 'retired' | 'superseded';

export const STATUS_LABEL: Record<MemoryStatus, string> = { valid: '유효', overdue: '기한 지남', retired: '보관됨', superseded: '대체됨' };

const SOURCE_LABEL: Record<string, string> = { conversation: '대화', slack: '슬랙', page: '페이지', web: '웹', repo: '저장소', user: '사용자' };

const ACTION_LABEL: Record<string, string> = {
  create: '생성',
  update: '수정',
  link: '관계 추가',
  unlink: '관계 해제',
  retire: '보관',
  supersede: '대체',
  extend: '기한 연장',
  forget: '삭제',
};

/** 관계 이름. 앞은 이 기억에서 나가는 쪽, 뒤는 들어오는 쪽에서 본 이름 */
const REL_LABEL: Record<string, [string, string]> = {
  uses: ['쓰는 기술', '쓰는 프로젝트'],
  has_pattern: ['확인된 위험 패턴', '이 패턴이 있는 프로젝트'],
  matches: ['해당하는 기술과 패턴', '해당하는 경보'],
  found_in: ['처음 발견된 프로젝트', '여기서 발견된 경보'],
  affects: ['영향 받는 프로젝트', '영향을 준 경보'],
  follows: ['따르는 규칙', '따르는 프로젝트'],
  applies_to: ['해당하는 프로젝트', '이 프로젝트에만 해당하는 규칙, 사례, 할 일'],
  proposes: ['제안한 규칙', '이 규칙을 제안한 경보'],
  supersedes: ['대체된 이전 기억', '대체한 새 기억'],
  related: ['관련 기억', '관련 기억'],
};

/** rev 를 올리는 쓰기와 만들기. 그때의 내용을 볼 수 있다 */
export const SNAPSHOT_ACTIONS = new Set(['create', 'update', 'retire', 'supersede', 'extend']);

export function kindLabel(kind: string, subtype?: string | null): string {
  const k = KIND_LABEL[kind as MemoryKind] ?? kind;
  return subtype ? `${k}, ${SUBTYPE_LABEL[subtype] ?? subtype}` : k;
}

export const areaLabel = (a: string): string => AREA_LABEL[a] ?? a;
export const sourceLabel = (s: string): string => SOURCE_LABEL[s] ?? s;
export const actionLabel = (a: string): string => ACTION_LABEL[a] ?? a;

export function relLabel(rel: string, dir: 'out' | 'in'): string {
  const pair = REL_LABEL[rel];
  if (!pair) return rel;
  return dir === 'out' ? pair[0] : pair[1];
}

export interface MemoryName {
  id: string;
  kind: string;
  title: string;
  status: MemoryStatus;
  subtype?: string;
}

export interface MemorySummary extends MemoryName {
  review_due: string;
  areas: string[];
  tags: string[];
  basis: 'user' | 'ai';
  updated_at: string;
  security?: boolean;
  snippet?: string;
}

export interface Source {
  kind: string;
  ref?: string;
  at: string;
  note?: string;
}

export interface MemoryLink extends MemoryName {
  rel: string;
  dir: 'out' | 'in';
  props?: Record<string, unknown>;
}

export interface Memory extends Omit<MemorySummary, 'subtype' | 'security' | 'snippet'> {
  subtype: string | null;
  security: boolean;
  rev: number;
  sources: Source[];
  props: Record<string, unknown>;
  created_at: string;
  body: Block[];
  /** 본문이 가리키는 기억의 이름 */
  memories: Record<string, MemoryName>;
  links?: MemoryLink[];
  superseded_by?: string;
}

export interface HistoryLine {
  rev: number;
  action: string;
  reason: string | null;
  at: string;
  /** 쓴 키의 이름. 폐기한 키도 이름이 남는다 */
  key: string | null;
  link?: { rel: string; id: string; title?: string };
}

export interface MemoryList {
  results: MemorySummary[];
  counts: Record<MemoryKind, number>;
  overdue: number;
  /** 내린 것과 대체된 것까지 센 기억 */
  stored: number;
}
