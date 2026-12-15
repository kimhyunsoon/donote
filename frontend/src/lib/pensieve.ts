import { dateLabel } from './dates';
import type { Block } from './page';

// Pensieve 는 외부 AI 가 쓰는 기억이다. 화면은 열람과 전체 기억 제안의 승인, 반려, 철회만 하고, 서버의 코드 값을 한글로 보인다

/** 연결한 AI 에게 Pensieve 처음 설정을 부탁하는 첫 문장 */
export const SETUP_ASK = 'Pensieve 처음 설정을 도와줘';

export const KINDS = ['rule', 'case', 'project', 'chore'] as const;
export type MemoryKind = (typeof KINDS)[number];

export const KIND_LABEL: Record<MemoryKind, string> = {
  rule: '규칙',
  case: '사례',
  project: '프로젝트',
  chore: '할 일',
};

/** 종류마다 태그 색 */
export const KIND_COLOR: Record<MemoryKind, number> = { rule: 4, case: 6, project: 8, chore: 12 };

const SUBTYPE_LABEL: Record<string, string> = {
  must: '반드시',
  default: '기본',
  fix: '문제 해결',
  howto: '방법',
  decision: '결정',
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
  found_in: ['처음 발견된 프로젝트', '여기서 발견된 할 일'],
  affects: ['영향 받는 프로젝트', '영향을 준 할 일'],
  follows: ['따르는 규칙', '따르는 프로젝트'],
  applies_to: ['해당하는 프로젝트', '이 프로젝트에만 해당하는 규칙, 사례, 할 일'],
  proposes: ['제안한 규칙', '이 규칙을 제안한 할 일'],
  supersedes: ['대체된 이전 기억', '대체한 새 기억'],
  related: ['관련 기억', '관련 기억'],
  // 지금은 만들 수 없고 이력에만 남은 관계
  uses: ['쓰는 기술', '쓰는 프로젝트'],
  has_pattern: ['확인된 위험 패턴', '이 패턴이 있는 프로젝트'],
  matches: ['해당하는 기술과 패턴', '해당하는 할 일'],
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

/** all 은 모든 계정이 함께 읽는 전체 기억, personal 은 이 계정만의 기억 */
export type Layer = 'all' | 'personal';

export interface MemoryName {
  id: string;
  kind: string;
  title: string;
  status: MemoryStatus;
  subtype?: string;
  layer?: Layer;
}

export interface MemorySummary extends MemoryName {
  review_due: string;
  areas: string[];
  keys: string[];
  basis: 'user' | 'ai';
  updated_at: string;
  security?: boolean;
  snippet?: string;
  /** 이 계정에서 끈 전체 기억 */
  off?: boolean;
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
  /** 이 계정이 주인이라 AI 가 바로 고칠 수 있다 */
  mine: boolean;
  off?: boolean;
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
  /** 이 계정에서 끈 전체 기억. 보관에서만 온다 */
  off: MemorySummary[];
  counts: Record<MemoryKind, number>;
  overdue: number;
  /** 내린 것과 대체된 것까지 센 기억 */
  stored: number;
}

export type ProposalAction = 'create' | 'update' | 'off';
export type ProposalStatus = 'pending' | 'approved' | 'rejected' | 'withdrawn';

export const PROPOSAL_ACTION_LABEL: Record<ProposalAction, string> = { create: '덧붙이기', update: '고치기', off: '끄기' };
export const PROPOSAL_STATUS_LABEL: Record<ProposalStatus, string> = { pending: '대기', approved: '승인됨', rejected: '반려됨', withdrawn: '철회됨' };
/** 제안 상태마다 칩 색(태그 색 번호). 제안 종류 칩은 7 */
export const PROPOSAL_STATUS_COLOR: Record<ProposalStatus, number> = { pending: 2, approved: 8, rejected: 5, withdrawn: 4 };

/** 제안이 바꾸는 칸의 이름 */
const FIELD_LABEL: Record<string, string> = {
  title: '제목',
  kind: '종류',
  body: '본문',
  areas: '영역',
  keys: '찾기 낱말',
  sources: '출처',
  basis: '근거',
  security: '보안',
  props: '속성',
  review_due: '검토 기한',
  links: '관계',
};
export const fieldLabel = (k: string): string => FIELD_LABEL[k] ?? k;

export interface ProposalSummary {
  id: string;
  action: ProposalAction;
  status: ProposalStatus;
  /** 제안한 계정의 이름 */
  by: string | null;
  title: string;
  created_at: string;
  decided_at: string | null;
}

export interface ProposalList {
  proposals: ProposalSummary[];
  /** 이 계정이 전체 기억의 주인이다 */
  owner: boolean;
  pending: number;
}

export interface ProposalField {
  key: string;
  /** 지금 값. 덧붙이기면 없다. 모양은 칸마다 다르다 */
  now: unknown;
  proposed: unknown;
}

type LinkEnd = { id: string; title?: string } | null;

const str = (v: unknown): string => (typeof v === 'string' ? v : JSON.stringify(v));
const list = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);

function endText(e: LinkEnd): string {
  if (e === null) return '이 기억';
  return e.title ?? '보이지 않는 기억';
}

/** 제안 칸의 값을 화면 글로 */
export function fieldText(key: string, v: unknown): string {
  if (v === null || v === undefined) return '없음';
  switch (key) {
    case 'kind': {
      const k = v as { kind: string; subtype?: string | null };
      return kindLabel(k.kind, k.subtype);
    }
    case 'areas':
      return list(v).map((a) => areaLabel(str(a))).join(', ');
    case 'keys':
      return list(v).map((t) => `#${str(t)}`).join(' ');
    case 'sources':
      return list(v)
        .map((x) => {
          const src = x as Partial<Source>;
          return [sourceLabel(src.kind ?? ''), src.ref, src.note, src.at ? dateLabel(src.at) : undefined].filter(Boolean).join(', ');
        })
        .join('\n');
    case 'basis':
      return v === 'ai' ? 'AI 추론(사용자가 확인하지 않음)' : '사용자가 말하거나 확인함';
    case 'security':
      return v === true ? '해당' : '해당 없음';
    case 'review_due':
      return dateLabel(str(v));
    case 'props':
      return Object.entries(v as Record<string, unknown>)
        .map(([k, x]) => `${k}: ${str(x)}`)
        .join('\n');
    case 'links':
      return list(v)
        .map((x) => {
          const l = x as { rel: string; from: LinkEnd; to: LinkEnd };
          if (l.from === null) return `${relLabel(l.rel, 'out')}: ${endText(l.to)}`;
          if (l.to === null) return `${relLabel(l.rel, 'in')}: ${endText(l.from)}`;
          return `${endText(l.from)}, ${relLabel(l.rel, 'out')}: ${endText(l.to)}`;
        })
        .join('\n');
    default:
      return str(v);
  }
}

export interface Proposal extends Omit<ProposalSummary, 'title'> {
  reason: string | null;
  decided_note: string | null;
  result_id: string | null;
  /** 고치기와 끄기의 대상 */
  entry: (MemoryName & { rev: number; text: string }) | null;
  base_rev: number | null;
  now_rev: number | null;
  /** 제안한 뒤 대상이 바뀌었다 */
  moved: boolean;
  fields: ProposalField[];
  can_decide: boolean;
  can_withdraw: boolean;
}
