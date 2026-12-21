import { ApiError, api } from '../lib/api';
import { EVERY, KINDS, type HistoryLine, type Layer, type Memory, type MemoryKind, type MemoryList, type MemoryName, type MemorySummary, type MemoryTeam, type Proposal, type ProposalList, type ProposalSummary } from '../lib/pensieve';

type State = 'idle' | 'loading' | 'ready' | 'missing' | 'error';

/** 낱말을 치는 동안 기다리는 사이(ms) */
const TYPING = 250;

const zero = (): Record<MemoryKind, number> => Object.fromEntries(KINDS.map((k) => [k, 0])) as Record<MemoryKind, number>;

class Pensieve {
  /** 고른 계층의 유효한 기억 수. 종류별 */
  counts = $state.raw<Record<MemoryKind, number>>(zero());
  overdue = $state(0);
  /** 고른 계층에서 내린 것까지 센 기억 */
  stored = $state(0);
  /** 개수를 한 번이라도 읽었는지 */
  known = $state(false);

  query = $state('');
  kind = $state<MemoryKind | null>(null);
  /** 이 계층의 기억만. 없으면 내 기억(회사, 속한 팀, 개인), EVERY 면 속하지 않은 팀까지 */
  layer = $state<Layer | null>(null);
  /** 고를 수 있는 팀 */
  teams = $state.raw<MemoryTeam[]>([]);
  /** 읽기만 하는 속하지 않은 팀 */
  others = $state.raw<MemoryTeam[]>([]);
  /** 내린 것과 대체된 것만 */
  retired = $state(false);
  /** 기한 지난 것만 */
  due = $state(false);
  list = $state.raw<MemorySummary[]>([]);
  /** 기한 지난 기억. 보관에서만 채운다(현재에도 함께 보인다) */
  late = $state.raw<MemorySummary[]>([]);
  listState = $state<State>('idle');

  proposals = $state.raw<ProposalSummary[]>([]);
  /** 기다리는 제안 수. 오너는 모든 계정의 것, 다른 계정은 자기 것 */
  pending = $state(0);
  /** 이 계정이 오너인 계층(회사나 팀)이 있다 */
  owner = $state(false);
  proposalsState = $state<State>('idle');
  proposal = $state.raw<Proposal | null>(null);
  proposalState = $state<State>('idle');

  entry = $state.raw<Memory | null>(null);
  entryState = $state<State>('idle');
  history = $state.raw<HistoryLine[]>([]);
  /** 이력에서 연 그때의 내용. 키는 rev */
  snapshots = $state.raw<Record<number, Memory | 'error'>>({});

  /** 지금 연 페이지를 가리키는 기억 */
  onPage = $state.raw<(MemoryName & { via: ('body' | 'source')[] })[]>([]);
  #onPageId: string | null = null;
  #onPageSeq = 0;

  #listSeq = 0;
  #entrySeq = 0;
  #proposalsSeq = 0;
  #proposalSeq = 0;
  /** 마지막으로 연 제안 */
  #openedProposal: string | null = null;
  /** 마지막으로 연 기억 */
  #opened: string | null = null;
  #typing: ReturnType<typeof setTimeout> | undefined;

  /** 본문의 기억 참조가 가리키는 기억 */
  nameOf(id: string): MemoryName | undefined {
    const found = this.entry?.memories[id];
    if (found) return found;
    for (const s of Object.values(this.snapshots)) if (s !== 'error' && s.memories[id]) return s.memories[id];
    return undefined;
  }

  get total(): number {
    return KINDS.reduce((n, k) => n + this.counts[k], 0);
  }

  /** 보관 탭의 개수. 내린 것, 대체된 것, 기한 지난 것(종류별 개수에서 빠진다) */
  get shelved(): number {
    return Math.max(0, this.stored - this.total);
  }

  async load(): Promise<void> {
    clearTimeout(this.#typing);
    const seq = ++this.#listSeq;
    if (this.listState !== 'ready') this.listState = 'loading';
    const q = new URLSearchParams();
    if (this.query.trim()) q.set('q', this.query.trim());
    if (this.kind) q.set('kind', this.kind);
    if (this.layer) q.set('layer', this.layer);
    if (this.due) q.set('due', '1');
    else if (this.retired) q.set('retired', '1');
    const late = new URLSearchParams(q);
    late.delete('retired');
    late.set('due', '1');
    try {
      const [got, lateGot] = await Promise.all([api<MemoryList>(`/api/pensieve?${q}`), this.retired && !this.due ? api<MemoryList>(`/api/pensieve?${late}`) : null]);
      // 먼저 떠난 요청이 늦게 오면 버린다
      if (seq !== this.#listSeq) return;
      this.teams = got.teams;
      this.others = got.others;
      // 고른 팀이 없어졌으면 고르기 칸에 없는 값이 남지 않게 내 기억으로 돌린다
      if (this.layer && this.layer !== 'all' && this.layer !== 'personal' && this.layer !== EVERY && ![...got.teams, ...got.others].some((t) => t.id === this.layer)) {
        this.layer = null;
        return await this.load();
      }
      this.list = got.results;
      this.late = lateGot?.results ?? [];
      this.counts = got.counts;
      this.overdue = got.overdue;
      this.stored = got.stored;
      this.known = true;
      this.listState = 'ready';
    } catch {
      if (seq !== this.#listSeq) return;
      this.listState = 'error';
    }
  }

  /** 거르기를 바꾸고 다시 읽는다. 낱말은 다 칠 때까지 기다린다 */
  filter(next: { query?: string; kind?: MemoryKind | null; layer?: Layer | null; retired?: boolean; due?: boolean }): void {
    if (next.query !== undefined) this.query = next.query;
    if (next.kind !== undefined) this.kind = next.kind;
    if (next.layer !== undefined) this.layer = next.layer;
    if (next.retired !== undefined) this.retired = next.retired;
    if (next.due !== undefined) this.due = next.due;
    clearTimeout(this.#typing);
    if (next.query !== undefined && Object.keys(next).length === 1) this.#typing = setTimeout(() => void this.load(), TYPING);
    else void this.load();
  }

  async open(id: string): Promise<void> {
    this.#opened = id;
    const seq = ++this.#entrySeq;
    if (this.entry?.id !== id) {
      this.entry = null;
      this.history = [];
      this.snapshots = {};
      this.entryState = 'loading';
    }
    try {
      const [entry, h] = await Promise.all([api<Memory>(`/api/pensieve/${id}`), api<{ history: HistoryLine[] }>(`/api/pensieve/${id}/history`)]);
      if (seq !== this.#entrySeq) return;
      if (this.entry?.rev !== entry.rev) this.snapshots = {};
      this.entry = entry;
      this.history = h.history;
      this.entryState = 'ready';
    } catch (e) {
      if (seq !== this.#entrySeq) return;
      this.entryState = e instanceof ApiError && e.status === 404 ? 'missing' : 'error';
    }
  }

  /** 그 기억의 화면을 떠났다. 그사이 다른 기억을 열었으면 그대로 둔다 */
  leave(id?: string): void {
    if (id !== undefined && this.#opened !== id) return;
    this.#opened = null;
    this.#entrySeq += 1;
    this.entry = null;
    this.history = [];
    this.snapshots = {};
    this.entryState = 'idle';
  }

  async snapshot(id: string, rev: number): Promise<void> {
    if (this.snapshots[rev] && this.snapshots[rev] !== 'error') return;
    try {
      const got = await api<Memory>(`/api/pensieve/${id}/history/${rev}`);
      if (this.entry?.id === id) this.snapshots = { ...this.snapshots, [rev]: got };
    } catch {
      if (this.entry?.id === id) this.snapshots = { ...this.snapshots, [rev]: 'error' };
    }
  }

  async loadProposals(): Promise<void> {
    const seq = ++this.#proposalsSeq;
    if (this.proposalsState !== 'ready') this.proposalsState = 'loading';
    try {
      const got = await api<ProposalList>('/api/pensieve/proposals');
      if (seq !== this.#proposalsSeq) return;
      this.proposals = got.proposals;
      this.pending = got.pending;
      this.owner = got.owner;
      this.proposalsState = 'ready';
    } catch {
      if (seq !== this.#proposalsSeq) return;
      this.proposalsState = 'error';
    }
  }

  async openProposal(id: string): Promise<void> {
    this.#openedProposal = id;
    const seq = ++this.#proposalSeq;
    if (this.proposal?.id !== id) {
      this.proposal = null;
      this.proposalState = 'loading';
    }
    try {
      const got = await api<Proposal>(`/api/pensieve/proposals/${id}`);
      if (seq !== this.#proposalSeq) return;
      this.proposal = got;
      this.proposalState = 'ready';
    } catch (e) {
      if (seq !== this.#proposalSeq) return;
      this.proposalState = e instanceof ApiError && e.status === 404 ? 'missing' : 'error';
    }
  }

  leaveProposal(id: string): void {
    if (this.#openedProposal !== id) return;
    this.#openedProposal = null;
    this.#proposalSeq += 1;
    this.proposal = null;
    this.proposalState = 'idle';
  }

  /**
   * 제안을 정한다. 성공하면 null, 실패하면 서버의 까닭(changed, conflict 등).
   * 어느 쪽이든 제안과 목록을 다시 읽는다
   */
  async decide(id: string, what: 'approve' | 'reject' | 'withdraw', body: Record<string, unknown> = {}): Promise<string | null> {
    let fail: string | null = null;
    try {
      await api(`/api/pensieve/proposals/${id}/${what}`, { method: 'POST', body: JSON.stringify(body) });
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      fail = e.code || 'error';
    }
    await Promise.all([this.openProposal(id), this.loadProposals()]);
    return fail;
  }

  /** 이 계정의 기억을 보관한다. 성공하면 null, 실패하면 서버의 까닭. 어느 쪽이든 기억과 목록을 다시 읽는다 */
  async retire(id: string): Promise<string | null> {
    let fail: string | null = null;
    try {
      await api(`/api/pensieve/${id}/retire`, { method: 'POST', body: '{}' });
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      fail = e.code || 'error';
    }
    this.changed([id]);
    return fail;
  }

  /** 제안 알림이 왔다. 보고 있는 제안과 목록을 다시 읽는다 */
  proposalsChanged(): void {
    if (this.proposalsState !== 'idle') void this.loadProposals();
    const open = this.#openedProposal;
    if (open) void this.openProposal(open);
  }

  /** 페이지를 가리키는 기억을 읽는다. 못 읽으면 비워 두고 페이지는 그대로 보인다 */
  async loadPage(id: string | null): Promise<void> {
    const seq = ++this.#onPageSeq;
    if (id !== this.#onPageId) this.onPage = [];
    this.#onPageId = id;
    if (!id) return;
    try {
      const got = await api<{ memories: (MemoryName & { via: ('body' | 'source')[] })[] }>(`/api/pensieve/pages/${encodeURIComponent(id)}`);
      if (seq === this.#onPageSeq) this.onPage = got.memories;
    } catch {
      if (seq === this.#onPageSeq) this.onPage = [];
    }
  }

  /** 외부 AI 가 기억을 바꿨다. 보고 있는 것만 다시 읽는다 */
  changed(ids: readonly string[]): void {
    if (this.#onPageId) void this.loadPage(this.#onPageId);
    if (this.known || this.listState !== 'idle') void this.load();
    // 무엇이 바뀌었는지 모르면 오너인 계층도 달라졌을 수 있다
    if (ids.length === 0 && this.proposalsState !== 'idle') void this.loadProposals();
    const open = this.entry?.id;
    if (open && (ids.length === 0 || ids.includes(open))) void this.open(open);
  }

  clear(): void {
    this.#listSeq += 1;
    this.#onPageSeq += 1;
    this.#onPageId = null;
    this.onPage = [];
    this.leave();
    this.counts = zero();
    this.overdue = 0;
    this.stored = 0;
    this.known = false;
    this.layer = null;
    this.teams = [];
    this.others = [];
    this.list = [];
    this.late = [];
    this.listState = 'idle';
    this.#proposalsSeq += 1;
    this.proposals = [];
    this.pending = 0;
    this.owner = false;
    this.proposalsState = 'idle';
    if (this.#openedProposal) this.leaveProposal(this.#openedProposal);
  }
}

export const pensieve = new Pensieve();
