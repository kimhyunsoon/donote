import { session } from '../stores/session.svelte';
import type { Block } from './page';

// Pensieve 는 외부 AI 가 쓰는 기억이다. 화면은 열람과 계층 기억 제안의 승인, 반려, 철회, 관리만 하고, 서버의 코드 값을 한글로 보인다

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

export type MemoryStatus = 'valid' | 'overdue' | 'expired' | 'retired' | 'superseded';

export const STATUS_LABEL: Record<MemoryStatus, string> = { valid: '유효', overdue: '기한 지남', expired: '만료', retired: '보관됨', superseded: '대체됨' };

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

export const kindLabel = (kind: string): string => KIND_LABEL[kind as MemoryKind] ?? kind;
/** 종류 안의 구분. 상세에서만 보인다 */
export const subtypeLabel = (s: string): string => SUBTYPE_LABEL[s] ?? s;

export const areaLabel = (a: string): string => AREA_LABEL[a] ?? a;
export const sourceLabel = (s: string): string => SOURCE_LABEL[s] ?? s;
export const actionLabel = (a: string): string => ACTION_LABEL[a] ?? a;

export function relLabel(rel: string, dir: 'out' | 'in'): string {
  const pair = REL_LABEL[rel];
  if (!pair) return rel;
  return dir === 'out' ? pair[0] : pair[1];
}

/** 관리자가 정한 회사 이름. 모든 계정이 함께 읽는 기억(all)에 붙는다 */
export const company = (): string => session.company || '회사';

/** all 은 모든 계정이 함께 읽는 기억(화면에서는 회사 이름), personal 은 이 계정만의 기억, 그 밖은 팀 id(구성원만 읽는 팀 기억) */
export type Layer = string;

/** 고르기 칸에서 속하지 않은 팀까지 모두 보는 값. 고르지 않으면 내 기억(회사, 속한 팀, 개인)이다 */
export const EVERY = 'every';

/** 계층을 화면에 보이는 이름으로. 개인 기억은 없다 */
export function layerLabel(layer: Layer | undefined, name?: string): string | null {
  if (layer === 'all') return company();
  if (!layer || layer === 'personal') return null;
  return name ?? layer;
}

export interface LayerGroup<T extends MemoryName> {
  layer: Layer;
  name: string;
  items: T[];
}

/** 목록을 회사, 속한 팀, 개인, 속하지 않은 팀 차례로 묶는다. 묶음 안의 차례는 그대로다 */
export function byLayer<T extends MemoryName>(list: readonly T[]): LayerGroup<T>[] {
  const groups = new Map<Layer, LayerGroup<T>>();
  for (const m of list) {
    const layer = m.layer ?? 'personal';
    const g = groups.get(layer);
    if (g) g.items.push(m);
    else groups.set(layer, { layer, name: layerLabel(layer, m.layer_name) ?? '개인', items: [m] });
  }
  const rank = (g: LayerGroup<T>): number => (g.layer === 'all' ? 0 : g.layer === 'personal' ? 2 : g.items[0]?.other_team ? 3 : 1);
  return [...groups.values()].sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name, 'ko'));
}

export interface MemoryName {
  id: string;
  kind: string;
  title: string;
  status: MemoryStatus;
  subtype?: string;
  layer?: Layer;
  /** 팀 기억의 팀 이름 */
  layer_name?: string;
  /** 이 계정이 속하지 않은 팀의 기억. 읽기만 한다 */
  other_team?: boolean;
}

export interface MemorySummary extends MemoryName {
  review_due: string;
  areas: string[];
  keys: string[];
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
  /** 이 계정이 오너라 AI 가 바로 고칠 수 있다 */
  mine: boolean;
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

export interface MemoryTeam {
  id: string;
  name: string;
}

/** 개수는 모두 고른 계층의 것만 센다 */
export interface MemoryList {
  results: MemorySummary[];
  counts: Record<MemoryKind, number>;
  overdue: number;
  /** 내린 것과 대체된 것까지 센 기억 */
  stored: number;
  /** 이 계정이 속한 팀 */
  teams: MemoryTeam[];
  /** 이 계정이 속하지 않은 팀 */
  others: MemoryTeam[];
}

export interface GraphLink {
  from: string;
  to: string;
  rel: string;
}

export interface MemoryGraph {
  memories: MemoryName[];
  links: GraphLink[];
}

/** off 는 계정마다 끄던 옛 제안이라 지난 제안에만 있다 */
export type ProposalAction = 'create' | 'update' | 'retire' | 'extend' | 'off';
export type ProposalStatus = 'pending' | 'approved' | 'rejected' | 'withdrawn';

export const PROPOSAL_ACTION_LABEL: Record<ProposalAction, string> = { create: '덧붙이기', update: '고치기', retire: '내리기', extend: '기한 연장', off: '끄기' };
/** 제안 종류 이름. 승격은 덧붙이기와 따로 부른다 */
export const proposalLabel = (p: { action: ProposalAction; promote: boolean }): string => (p.promote ? '승격' : PROPOSAL_ACTION_LABEL[p.action]);
export const PROPOSAL_STATUS_LABEL: Record<ProposalStatus, string> = { pending: '대기', approved: '승인됨', rejected: '반려', withdrawn: '철회됨' };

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
  /** 승인하거나 반려한 주인의 이름 */
  decided_by: string | null;
  /** 아래 계층의 기억을 옮겨 오는 덧붙이기. 승인하면 원본이 내려진다 */
  promote: boolean;
}

export interface ProposalList {
  proposals: ProposalSummary[];
  /** 이 계정이 오너인 계층(회사나 팀)이 있다 */
  owner: boolean;
  pending: number;
}

export interface ProposalField {
  key: string;
  /** 지금 값. 덧붙이기면 없다. 모양은 칸마다 다르다 */
  now: unknown;
  proposed: unknown;
}

/** 기억이 걸리는 범위 */
export interface Scope {
  layer: Layer;
  /** 팀 기억의 팀 이름 */
  layer_name?: string;
  kind: string;
  /** Pensieve 안의 규칙이다 */
  house: boolean;
  /** applies_to 로 이 프로젝트에만 걸린다 */
  projects: { id: string; title: string }[];
}

/** 범위를 화면 글 한 문장으로 */
export function scopeText(s: Scope): string {
  const who = s.layer === 'all' ? '모든 계정' : s.layer === 'personal' ? '이 계정' : `${s.layer_name ?? s.layer} 구성원`;
  if (s.house) return `${who}의 Pensieve 사용에 적용돼요. 모든 세션에 본문까지 실려요.`;
  if (s.projects.length > 0) return `${who}의 프로젝트 ${s.projects.map((p) => p.title).join(', ')} 작업에 적용돼요.`;
  if (s.kind === 'rule') return `${who}의 모든 작업에 적용돼요. 모든 세션에 실려요.`;
  return `${who}이 읽어요.`;
}

/** 제안 화면이 그리는 기억 한 장. 덧붙이기를 미리 본 것은 id 가 없다 */
export type MemorySheetData = Omit<Memory, 'mine' | 'id'> & { id: string | null };

export interface Proposal extends Omit<ProposalSummary, 'title'> {
  reason: string | null;
  decided_note: string | null;
  result_id: string | null;
  /** 고치기, 내리기, 기한 연장의 대상 */
  entry: (MemoryName & { rev: number; text: string }) | null;
  base_rev: number | null;
  now_rev: number | null;
  /** 제안한 뒤 대상이 바뀌었다 */
  moved: boolean;
  /** 기한 연장 제안이 적은 기한. 없으면 승인한 날부터 기본 날수 */
  review_due: string | null;
  /** 제안이 바꾸는 칸 */
  fields: ProposalField[];
  /** 지금 기억(제안한 때와 관계없이) */
  current: MemorySheetData | null;
  current_scope: Scope | null;
  /** 승인하면 생기거나 바뀔 기억. 지금 반영할 수 없으면 없다 */
  after: MemorySheetData | null;
  after_scope: Scope | null;
  /** 새로 쓰는 제안과 같은 주제일 수 있는 전체 기억 */
  similar: MemoryName[];
  /** 오너는 기다리는 것과 반려한 것을 승인한다 */
  can_approve: boolean;
  can_reject: boolean;
  can_withdraw: boolean;
}
