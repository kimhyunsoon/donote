import { ApiError, api } from '../lib/api';
import type { CellValue, FileMeta } from '../lib/doc';
import { linesOf, type Edit } from '../lib/edits';
import { calendar } from './calendar.svelte';
import { docs } from './docs.svelte';
import { library } from './library.svelte';
import { pending } from './pending.svelte';
import { session } from './session.svelte';
import { toast } from './toast.svelte';

/** 고칠 문서와 화면이 보던 내용의 해시 */
export interface Seen {
  path: string;
  rev: string;
}

/** 마크다운에서 파일을 붙일 자리. line 이 null 이면 문서 끝 */
interface Place extends Seen {
  line: number | null;
}

interface Attach extends Place {
  kind: 'attach';
  files: string[];
  done: (ok: boolean) => void;
}

type Job = Edit | Attach;

interface Saved {
  rev: string | null;
}

const CHANGED = '그사이 내용이 바뀌었어요';

function request(e: Job): [string, object] {
  const { path, rev } = e;
  if (e.kind === 'attach') return ['/api/edit/attach', { path, rev, line: e.line, files: e.files }];
  if (e.kind === 'checkbox') return ['/api/edit/checkbox', { path, rev, line: e.line, checked: e.checked }];
  const { key, value } = e;
  if (e.kind === 'cell') return ['/api/edit/cell', { path, rev, rowId: e.rowId, key, value }];
  return ['/api/edit/cell', { path, rev, eventId: e.eventId, key, value }];
}

class Edits {
  #queue: Job[] = [];
  #running = false;
  #held = new Set<Place>();

  checkbox(at: Seen, line: number, checked: boolean): void {
    this.#push({ kind: 'checkbox', path: at.path, rev: at.rev, line, checked });
  }

  cell(at: Seen, rowId: string, key: string, value: CellValue | null, files?: Record<string, FileMeta>): void {
    this.#push({ kind: 'cell', path: at.path, rev: at.rev, rowId, key, value, files });
  }

  event(at: Seen, eventId: string, key: 'done' | 'status', value: boolean | string | null): void {
    this.#push({ kind: 'event', path: at.path, rev: at.rev, eventId, key, value });
  }

  /** 파일을 올리는 동안 붙일 자리를 기억한다. 그사이 저장된 내 수정은 따라간다 */
  hold(at: Seen, line: number | null): Place {
    const held = { path: at.path, rev: at.rev, line };
    this.#held.add(held);
    return held;
  }

  release(held: Place): void {
    this.#held.delete(held);
  }

  /** 붙인 결과는 화면에서 미리 알 수 없어 저장된 뒤에 보인다 */
  attach(held: Place, files: string[]): Promise<boolean> {
    this.release(held);
    return new Promise((done) => this.#enqueue({ kind: 'attach', ...held, files, done }));
  }

  clear(): void {
    this.#queue = [];
    this.#held.clear();
    pending.drop(pending.list);
  }

  #push(edit: Edit): void {
    pending.add(edit);
    this.#enqueue(edit);
  }

  #enqueue(job: Job): void {
    this.#queue.push(job);
    if (!this.#running) void this.#run();
  }

  // 한 번에 하나씩 보낸다. 앞의 것이 저장되면 뒤의 것은 그 결과의 해시로 보낸다
  async #run(): Promise<void> {
    this.#running = true;
    for (let job = this.#queue.shift(); job; job = this.#queue.shift()) await this.#send(job);
    this.#running = false;
    if (session.state === 'in') await library.load();
  }

  async #send(job: Job): Promise<void> {
    const [url, body] = request(job);
    const sent = job.rev;
    try {
      const { rev } = await api<Saved>(url, { method: 'POST', body: JSON.stringify(body) });
      if (job.kind === 'attach') {
        const before = this.#lineCount(job.path);
        if (docs.path === job.path) await docs.refresh();
        const after = this.#lineCount(job.path);
        // 화면이 저장된 내용을 보고 있어야 줄이 얼마나 밀렸는지 안다
        if (docs.doc?.path === job.path && docs.doc.rev === rev) this.#follow(job.path, sent, rev, job.line, after - before);
        job.done(true);
        return;
      }
      docs.settle(job, sent, rev ?? '');
      calendar.settle(job, sent, rev ?? '');
      if (rev !== null) this.#follow(job.path, sent, rev, null, 0);
      pending.drop([job]);
    } catch (e) {
      // 같은 내용을 보고 누른 뒤의 것도 저장될 수 없다
      const stale = e instanceof ApiError && (e.status === 409 || e.status === 404);
      const lost = [job, ...(stale ? this.#queue.filter((q) => q.path === job.path && q.rev === sent) : [])];
      this.#queue = this.#queue.filter((q) => !lost.includes(q));
      pending.drop(lost.filter((q) => q.kind !== 'attach'));
      this.#failed(e, job.kind === 'attach' ? '이 자리에는 붙일 수 없어요' : '지금은 바꿀 수 없어요');
      for (const q of lost) if (q.kind === 'attach') q.done(false);
      await this.#reload(job.path);
    }
  }

  #lineCount(path: string): number {
    const d = docs.doc;
    return d?.path === path && d.kind === 'md' ? linesOf(d.text).length : 0;
  }

  /** 같은 내용을 보고 누른 것들이 저장된 결과를 가리키게 한다. `after` 뒤의 줄은 밀린 만큼 옮긴다 */
  #follow(path: string, sent: string, rev: string, after: number | null, by: number): void {
    for (const s of [...this.#queue, ...this.#held]) {
      if (s.path !== path || s.rev !== sent) continue;
      s.rev = rev;
      if (after !== null && 'line' in s && s.line !== null && s.line > after) s.line += by;
    }
    if (by !== 0) pending.touch();
  }

  #failed(e: unknown, refused: string): void {
    if (!(e instanceof ApiError)) toast.show('저장하지 못했어요');
    else if (e.status === 409 || e.status === 404) toast.show(CHANGED);
    else if (e.status === 400) toast.show(refused);
    else toast.show(e.message);
  }

  async #reload(path: string): Promise<void> {
    if (session.state !== 'in') return;
    await Promise.all([
      docs.path === path ? docs.refresh() : undefined,
      calendar.state === 'idle' ? undefined : calendar.load(true),
      library.load(),
    ]);
  }
}

export const edits = new Edits();
