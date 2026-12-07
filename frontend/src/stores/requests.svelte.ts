import { ApiError, api } from '../lib/api';
import { isActive, revertError, sendError, type Job } from '../lib/job';
import type { Piece } from '../lib/page';
import { load, save } from '../lib/storage';
import { claude } from './claude.svelte';
import type { Editor } from './editor.svelte';
import { lit } from './lit.svelte';
import { locks } from './locks.svelte';
import { pages } from './pages.svelte';
import { toast } from './toast.svelte';

const MAX_MINE = 30;
const MAX_CARDS = 3;

// 요청은 화면 바깥에 둔다. 페이지를 옮겨 다녀도 이어지고, 끝나면 보낸 기기에 결과를 띄운다
class Requests {
  /** 끝나지 않은 것. 처리하는 순서다 */
  active = $state.raw<Job[]>([]);
  /** 끝나서 띄운 것. 새것이 아래다 */
  cards = $state.raw<Job[]>([]);
  /** 끝난 것이 있을 때마다 는다 */
  version = $state(0);
  /** 보내는 중인 블럭 */
  #sending = $state.raw<ReadonlySet<string>>(new Set());
  /** 멈추라고 한 것 */
  #stopping = $state.raw<ReadonlySet<number>>(new Set());
  /** 기록을 지운 것 */
  #removed = $state.raw<ReadonlySet<number>>(new Set());
  /** 이 기기에서 보내고 아직 결과를 보지 못한 것 */
  #mine = new Set<number>(load<number[]>('asked', []));
  #seq = new Map<number, number>();
  /** 지우라고 보낸 것. 답보다 먼저 온 소켓 알림으로 다시 읽지 않는다 */
  #removing = new Set<number>();
  #loads = 0;

  /** 이 블럭의 요청 */
  of(block: string): Job | undefined {
    return this.active.find((j) => j.block === block);
  }

  /** 이 블럭을 보내는 중이거나 처리하는 중인지 */
  busy(block: string): boolean {
    return this.#sending.has(block) || this.of(block) !== undefined;
  }

  stopping(id: number): boolean {
    return this.#stopping.has(id);
  }

  removed(id: number): boolean {
    return this.#removed.has(id);
  }

  isMine(id: number): boolean {
    return this.#mine.has(id);
  }

  #remember(): void {
    save('asked', [...this.#mine].slice(-MAX_MINE));
  }

  #set(list: Job[]): void {
    this.active = list;
    this.#relock();
  }

  #relock(): void {
    locks.set([...this.#sending, ...this.active.flatMap((j) => (j.block === null ? [] : [j.block]))]);
  }

  #send(block: string, on: boolean): void {
    const next = new Set(this.#sending);
    if (on) next.add(block);
    else next.delete(block);
    this.#sending = next;
    this.#relock();
  }

  /** 모두 다시 읽는다. 보지 못한 사이에 끝난 것도 찾는다 */
  async load(): Promise<void> {
    const seq = ++this.#loads;
    try {
      const { jobs } = await api<{ jobs: Job[] }>('/api/jobs?active=1');
      if (seq !== this.#loads) return;
      const ids = new Set(jobs.map((j) => j.id));
      const ended = new Set([...this.active.map((j) => j.id), ...this.#mine].filter((id) => !ids.has(id)));
      this.#set(jobs);
      await Promise.all([...ended].map((id) => this.told(id)));
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
    }
  }

  /** 상태나 하던 일이 바뀌었다 */
  async told(id: number): Promise<void> {
    if (this.#removed.has(id) || this.#removing.has(id)) return;
    const seq = (this.#seq.get(id) ?? 0) + 1;
    this.#seq.set(id, seq);
    try {
      const { job } = await api<{ job: Job }>(`/api/jobs/${id}`);
      if (this.#seq.get(id) === seq) await this.#put(job);
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      if (e.status === 404) this.#forget(id);
    }
  }

  /** 기록이 없어졌다. 다른 기기에서 지운 것도 여기로 온다 */
  #forget(id: number): void {
    if (this.#mine.delete(id)) this.#remember();
    this.#stop(id, false);
    this.dismiss(id);
    if (this.active.some((j) => j.id === id)) this.#set(this.active.filter((j) => j.id !== id));
    if (this.#removed.has(id)) return;
    this.#removed = new Set([...this.#removed, id]);
    this.version += 1;
  }

  async #put(job: Job): Promise<void> {
    const was = this.active.find((j) => j.id === job.id);
    if (isActive(job)) {
      this.#loads += 1;
      this.#set(was ? this.active.map((j) => (j.id === job.id ? job : j)) : [...this.active, job].sort((a, b) => a.id - b.id));
      return;
    }
    const mine = this.#mine.delete(job.id);
    if (mine) this.#remember();
    this.#stop(job.id, false);
    // 로그인이 풀려 실패했거나, 쓸 수 없다고 알린 뒤 다시 통과했을 수 있다
    if ((was || mine) && (job.status === 'failed' || claude.blocked)) void claude.check();
    this.cards = this.cards.map((j) => (j.id === job.id ? job : j)).filter((j) => j.status !== 'reverted');
    if (!was && !mine) {
      this.version += 1;
      return;
    }
    this.#loads += 1;
    // 결과를 먼저 보이고 요청의 자리를 푼다
    if (job.status === 'done') await this.#show(job);
    this.#set(this.active.filter((j) => j.id !== job.id));
    this.version += 1;
    if (!mine) return;
    if (job.status === 'cancelled') {
      if (job.block === null) toast.show('요청을 취소했어요.');
    } else if (job.status !== 'reverted') this.cards = [...this.cards.filter((j) => j.id !== job.id), job].slice(-MAX_CARDS);
  }

  /** 바뀐 블럭과 행을 잠시 비춘다 */
  async #show(job: Job): Promise<void> {
    const here = job.spots?.find((s) => s.page === pages.id);
    if (!here || pages.id === null) return;
    await pages.reload(pages.id);
    lit.show(here.blocks, here.rows);
  }

  #stop(id: number, on: boolean): void {
    if (this.#stopping.has(id) === on) return;
    const next = new Set(this.#stopping);
    if (on) next.add(id);
    else next.delete(id);
    this.#stopping = next;
  }

  async #create(body: Record<string, unknown>): Promise<Job> {
    const { job, unread } = await api<{ job: Job; unread: string[] }>('/api/jobs', { method: 'POST', body: JSON.stringify(body) });
    this.#mine.add(job.id);
    this.#remember();
    if (unread.length > 0) toast.show(`${unread.join(', ')} 의 내용은 볼 수 없는 종류라 이름만 보냈어요.`, 7000);
    await this.told(job.id);
    return job;
  }

  /** 블럭에 적은 글을 요청한다. 보내지 못하면 까닭 */
  async sendBlock(editor: Editor, id: string): Promise<string> {
    if (this.busy(id)) return '';
    if (editor.conflicts.has(id)) return '어느 글을 쓸지 먼저 골라 주세요.';
    if (editor.uploading([id])) return '올리는 중인 파일이 있어요. 다 올린 뒤 보내 주세요.';
    this.#send(id, true);
    editor.writing = null;
    try {
      await editor.flush();
      const rev = editor.savedRev(id);
      if (rev === null) return '글을 아직 저장하지 못했어요. 잠시 뒤 다시 보내 주세요.';
      await this.#create({ page: editor.id, block: id, rev });
      return '';
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      return sendError(e.code);
    } finally {
      this.#send(id, false);
    }
  }

  /** AI 창과 모바일의 요청. 보내지 못하면 까닭 */
  async send(c: readonly Piece[], page: string | null, thread: number | null): Promise<string> {
    // 보던 글까지 저장한 뒤에 시작한다
    await pages.flush();
    try {
      await this.#create({ c, page, thread });
      return '';
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      return sendError(e.code);
    }
  }

  async cancel(id: number): Promise<void> {
    if (this.#stopping.has(id)) return;
    this.#stop(id, true);
    try {
      await api(`/api/jobs/${id}/cancel`, { method: 'POST' });
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      this.#stop(id, false);
      toast.show(e.code === 'too_late' ? '이미 결과를 넣고 있어서 취소하지 못했어요.' : '취소하지 못했어요.');
    }
    await this.told(id);
  }

  async retry(job: Job): Promise<void> {
    this.dismiss(job.id);
    try {
      const { job: again } = await api<{ job: Job }>(`/api/jobs/${job.id}/retry`, { method: 'POST' });
      this.#mine.add(again.id);
      this.#remember();
      await this.told(again.id);
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      toast.show(sendError(e.code));
    }
  }

  /** 되돌렸으면 true */
  async revert(job: Job): Promise<boolean> {
    await pages.flush();
    try {
      await api(`/api/jobs/${job.id}/revert`, { method: 'POST' });
      this.dismiss(job.id);
      if (pages.id !== null) await pages.reload(pages.id);
      if (job.block !== null && pages.editor?.get(job.block)) lit.show([job.block]);
      toast.show('되돌렸어요.');
      return true;
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      toast.show(revertError(e.code), 6000);
      return false;
    } finally {
      this.version += 1;
    }
  }

  /** 끝난 요청의 기록을 지운다. 문서는 그대로다. 지웠으면 true */
  async remove(job: Job): Promise<boolean> {
    this.#removing.add(job.id);
    try {
      await api(`/api/jobs/${job.id}`, { method: 'DELETE' });
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      if (e.status !== 404) {
        toast.show(e.code === 'active' ? '처리 중인 요청은 취소한 뒤에 지울 수 있어요.' : '지우지 못했어요. 잠시 뒤 다시 해 주세요.');
        return false;
      }
    } finally {
      this.#removing.delete(job.id);
    }
    this.#forget(job.id);
    return true;
  }

  dismiss(id: number): void {
    this.cards = this.cards.filter((j) => j.id !== id);
  }

  clear(): void {
    this.#loads += 1;
    this.#set([]);
    this.cards = [];
    this.#mine.clear();
    this.#remember();
  }
}

export const requests = new Requests();
