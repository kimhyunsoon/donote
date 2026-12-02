import type { StoredFile } from '../lib/files';
import type { Job, Names } from '../lib/job';
import type { PageName, Piece } from '../lib/page';
import { keyOfPieces, settled, splice, tidy } from '../lib/pieces';
import { pages } from './pages.svelte';
import { requests } from './requests.svelte';
import { toast } from './toast.svelte';
import { uploads, type Owner } from './uploads.svelte';

// 보내기 전의 요청 글. 창을 닫거나 페이지를 옮겨도 남는다
class Ask implements Owner {
  readonly id = '';
  c = $state.raw<Piece[]>([]);
  names = $state.raw<Names>({ pages: {}, files: {}, users: {} });
  /** 모든 페이지에 요청하는지 */
  everywhere = $state(false);
  #follow = $state.raw<Job | null>(null);
  sending = $state(false);
  /** 커서를 두라고 할 때마다 는다 */
  wanted = $state(0);

  /** 이어서 요청할 것. 기록을 지운 요청에는 잇지 않는다 */
  get follow(): Job | null {
    const j = this.#follow;
    return j && !requests.removed(j.id) ? j : null;
  }

  set follow(j: Job | null) {
    this.#follow = j;
  }

  get uploading(): boolean {
    return uploads.open(this).length > 0;
  }

  get ready(): boolean {
    return !this.sending && !this.uploading && settled(this.c).some((p) => typeof p !== 'string' || p.trim() !== '');
  }

  /** 요청할 페이지. 모든 페이지면 null */
  get page(): PageName | null {
    return this.everywhere ? null : pages.page;
  }

  set(c: readonly Piece[]): void {
    this.c = tidy(c);
    uploads.follow(this, new Set(this.c.flatMap((p) => (typeof p !== 'string' && 'up' in p ? [p.up] : []))));
  }

  /** 글 사이에 넣고 그 뒤의 자리를 준다 */
  put(at: number, pieces: readonly Piece[]): number {
    this.set(splice(this.c, at, at, pieces));
    return at + pieces.length;
  }

  attach(at: number, files: readonly File[]): number {
    return this.put(at, files.map((f): Piece => ({ up: uploads.make(this, f).id })));
  }

  addFile(at: number, { id, ...meta }: StoredFile): number {
    this.names = { ...this.names, files: { ...this.names.files, [id]: meta } };
    return this.put(at, [{ file: id }]);
  }

  addPage(at: number, name: PageName): number {
    this.names = { ...this.names, pages: { ...this.names.pages, [name.id]: name } };
    return this.put(at, [{ page: name.id }]);
  }

  uploaded(up: string, { id, ...meta }: StoredFile): void {
    this.names = { ...this.names, files: { ...this.names.files, [id]: meta } };
    uploads.forget(up);
    this.set(this.c.map((p): Piece => (typeof p !== 'string' && 'up' in p && p.up === up ? { file: id } : p)));
  }

  /** 이 요청에 이어서 쓴다 */
  continue(job: Job): void {
    this.follow = job;
    this.everywhere = job.everywhere;
    this.wanted += 1;
  }

  async send(): Promise<boolean> {
    if (!this.ready) return false;
    const c = settled(this.c);
    const before = keyOfPieces(c);
    this.sending = true;
    // 이어서 요청하면 앞의 요청과 같은 곳을 본다
    const page = this.follow ? (this.follow.page?.id ?? null) : (this.page?.id ?? null);
    const why = await requests.send(c, page, this.follow?.threadId ?? null).finally(() => (this.sending = false));
    if (why !== '') {
      toast.show(why, 6000);
      return false;
    }
    this.follow = null;
    // 보내는 동안 더 쓴 글은 남긴다
    if (keyOfPieces(settled(this.c)) === before) this.set([]);
    return true;
  }

  clear(): void {
    this.set([]);
    uploads.drop(this);
    this.follow = null;
    this.everywhere = false;
  }
}

export const ask = new Ask();
