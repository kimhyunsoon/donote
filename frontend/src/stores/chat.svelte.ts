import { ApiError, api } from '../lib/api';
import { isActive, type Job, type JobEvent, type Thread } from '../lib/chat';
import { load, save } from '../lib/storage';
import { library } from './library.svelte';
import { prompt } from './prompt.svelte';
import { session } from './session.svelte';
import { toast } from './toast.svelte';

const EVERY = 1000;
const EVERY_LOST = 3000;
/** 새 대화를 고른 것 */
const FRESH = 0;

const REVERT_REFUSED: Record<string, string> = {
  changed_later: '그 뒤에 바뀐 내용이 있어 자동으로 되돌릴 수 없어요',
  file_gone: '이미 지운 파일이 들어 있어 되돌릴 수 없어요',
  mismatch: '되돌리면 다른 문서와 맞지 않아 자동으로 되돌릴 수 없어요',
  nothing_to_revert: '이미 되돌렸어요',
};

// 대화와 진행 중인 작업. 틀이 바뀌거나 다른 화면에 가 있어도 여기서 이어진다
class Chat {
  threads = $state.raw<Thread[]>([]);
  /** 보고 있는 대화. null 이면 새 대화 */
  threadId = $state<number | null>(null);
  jobs = $state.raw<Job[]>([]);
  state = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  error = $state('');
  sending = $state(false);
  /** 끝나지 않은 작업. 먼저 처리되는 것이 앞이다 */
  active = $state.raw<Job[]>([]);
  /** 끝났지만 아직 대화에서 보지 않은 작업 */
  finished = $state.raw<Job | null>(null);
  /** 되돌리지 못한 이유. 작업 번호마다 하나 */
  refused = $state.raw<Record<number, string>>({});
  #timer: ReturnType<typeof setTimeout> | undefined;
  #seq = 0;

  /** 화면에 다시 왔을 때도 부른다. 다른 기기에서 시킨 작업도 이어서 보인다 */
  async load(): Promise<void> {
    const seq = ++this.#seq;
    if (this.state !== 'ready') this.state = 'loading';
    try {
      const { threads } = await api<{ threads: Thread[] }>('/api/threads');
      if (seq !== this.#seq) return;
      this.threads = threads;
      const saved = load<number | null>('thread', null);
      const want = this.threadId ?? saved;
      const id = want === FRESH ? null : (threads.find((t) => t.id === want)?.id ?? (want === null ? threads[0]?.id : undefined));
      await this.#fetch(id ?? null, seq);
      await this.#track(threads.flatMap((t) => t.active), seq);
    } catch (e) {
      if (seq !== this.#seq) return;
      this.error = e instanceof ApiError ? e.message : '대화를 불러오지 못했어요';
      this.state = this.state === 'ready' ? 'ready' : 'error';
    }
  }

  async open(id: number): Promise<void> {
    const seq = ++this.#seq;
    this.#remember(id);
    this.jobs = [];
    this.state = 'loading';
    try {
      await this.#fetch(id, seq);
    } catch (e) {
      if (seq !== this.#seq) return;
      this.error = e instanceof ApiError ? e.message : '대화를 불러오지 못했어요';
      this.state = 'error';
    }
  }

  /** 새 대화. 첫 요청을 보낼 때 만들어진다 */
  start(): void {
    this.#seq += 1;
    this.#remember(null);
    this.jobs = [];
    this.state = 'ready';
  }

  /** 보냈으면 true. 못 보내면 쓰던 글이 남는다 */
  async send(): Promise<boolean> {
    const text = prompt.draft.trim();
    if (text === '' || this.sending) return false;
    this.sending = true;
    try {
      const body = JSON.stringify({ prompt: text, threadId: this.threadId, scopePath: prompt.scopePath });
      const { job } = await api<{ job: Job }>('/api/jobs', { method: 'POST', body });
      prompt.draft = '';
      prompt.scopePath = null;
      this.#add(job);
      return true;
    } catch (e) {
      toast.show(this.#whySend(e));
      if (e instanceof ApiError && e.status === 404) this.start();
      return false;
    } finally {
      this.sending = false;
    }
  }

  async retry(job: Job): Promise<void> {
    try {
      this.#add((await api<{ job: Job }>(`/api/jobs/${job.id}/retry`, { method: 'POST' })).job);
    } catch (e) {
      toast.show(this.#whySend(e));
    }
  }

  async cancel(job: Job): Promise<void> {
    try {
      const { job: now } = await api<{ job: Job }>(`/api/jobs/${job.id}/cancel`, { method: 'POST' });
      if (!isActive(now)) this.#ended(now);
    } catch (e) {
      // 그사이 끝났으면 다음 조회에서 결과가 보인다
      if (!(e instanceof ApiError && e.status === 409)) toast.show('취소하지 못했어요');
    }
  }

  async revert(job: Job): Promise<void> {
    try {
      const { job: now } = await api<{ job: Job }>(`/api/jobs/${job.id}/revert`, { method: 'POST' });
      this.#put(now);
      const { [job.id]: _, ...rest } = this.refused;
      this.refused = rest;
      await library.load();
    } catch (e) {
      const why = e instanceof ApiError ? REVERT_REFUSED[e.code] : undefined;
      if (why) this.refused = { ...this.refused, [job.id]: why };
      else toast.show('되돌리지 못했어요. 잠시 뒤 다시 시도해 주세요');
    }
  }

  clear(): void {
    this.#seq += 1;
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.threads = [];
    this.threadId = null;
    this.jobs = [];
    this.active = [];
    this.finished = null;
    this.refused = {};
    this.state = 'idle';
    save('thread', null);
  }

  #whySend(e: unknown): string {
    if (!(e instanceof ApiError)) return '보내지 못했어요';
    if (e.status === 413) return '요청이 너무 길어요. 나눠서 보내 주세요';
    if (e.status === 409) return '대상 문서를 찾을 수 없어요';
    return e.message;
  }

  #remember(id: number | null): void {
    this.threadId = id;
    save('thread', id ?? FRESH);
  }

  async #fetch(id: number | null, seq: number): Promise<void> {
    const jobs = id === null ? [] : (await api<{ jobs: Job[] }>(`/api/threads/${id}`)).jobs;
    if (seq !== this.#seq) return;
    this.#remember(id);
    this.jobs = jobs;
    this.state = 'ready';
  }

  /** 다른 대화의 것까지 끝나지 않은 작업을 따라간다 */
  async #track(ids: number[], seq: number): Promise<void> {
    const list = await Promise.all(
      ids.map(async (id) => {
        const here = this.jobs.find((j) => j.id === id);
        if (here) return here;
        const { job, events } = await api<{ job: Job; events: JobEvent[] }>(`/api/jobs/${id}`);
        return { ...job, events };
      }),
    );
    if (seq !== this.#seq) return;
    const now = list.filter(isActive).sort((a, b) => a.id - b.id);
    const ended = this.active.some((j) => !now.some((n) => n.id === j.id));
    this.active = now;
    if (ended) void library.load();
    this.#poll();
  }

  #add(job: Job): void {
    this.#seq += 1;
    this.#remember(job.threadId);
    this.state = 'ready';
    const started = { ...job, events: [] };
    this.jobs = [...this.jobs.filter((j) => j.threadId === job.threadId), started];
    this.active = [...this.active, started];
    this.finished = null;
    if (!this.threads.some((t) => t.id === job.threadId)) void this.#reloadThreads();
    this.#poll();
  }

  async #reloadThreads(): Promise<void> {
    try {
      this.threads = (await api<{ threads: Thread[] }>('/api/threads')).threads;
    } catch {
      // 목록은 다음에 열 때 다시 불러온다
    }
  }

  #put(job: Job): void {
    this.jobs = this.jobs.map((j) => (j.id === job.id ? { ...j, ...job } : j));
    this.active = this.active.map((j) => (j.id === job.id ? { ...j, ...job } : j));
  }

  #ended(job: Job): void {
    if (!this.active.some((j) => j.id === job.id)) return;
    this.#put(job);
    this.active = this.active.filter((j) => j.id !== job.id);
    if (job.status !== 'cancelled') this.finished = job;
    void library.load();
  }

  #poll(): void {
    if (this.#timer !== undefined || this.active.length === 0) return;
    this.#timer = setTimeout(() => void this.#ask(), EVERY);
  }

  async #ask(): Promise<void> {
    const first = this.active[0];
    let wait = EVERY;
    if (first && session.state === 'in') {
      try {
        const after = first.events?.at(-1)?.seq ?? 0;
        const { job, events } = await api<{ job: Job; events: JobEvent[] }>(`/api/jobs/${first.id}?after=${after}`);
        const now = this.active.find((j) => j.id === first.id);
        if (now) this.#put({ ...job, events: [...(now.events ?? []), ...events] });
        if (!isActive(job)) this.#ended(job);
      } catch (e) {
        if (e instanceof ApiError && e.status === 404) this.active = this.active.filter((j) => j.id !== first.id);
        wait = EVERY_LOST;
      }
    }
    this.#timer = undefined;
    if (session.state !== 'in' || this.active.length === 0) return;
    this.#timer = setTimeout(() => void this.#ask(), wait);
  }
}

export const chat = new Chat();
