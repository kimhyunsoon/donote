import { newId } from '../lib/blocks';
import { MAX_FILE, type StoredFile } from '../lib/files';
import { send, type Sent } from '../lib/upload';
import { network } from './network.svelte';
import { session } from './session.svelte';

const AT_ONCE = 2;
const AGAIN = [1500, 3000, 6000];

/** 올리는 파일이 놓인 페이지. 요청 글이면 id 가 빈 글이다 */
export interface Owner {
  readonly id: string;
  uploaded: (up: string, file: StoredFile) => void;
}

/**
 * waiting 은 차례를 기다리는 중, held 는 연결이나 로그인을 기다리는 중, failed 는 다시 시도할 것,
 * stopped 는 문서에서 빠져 멈춘 것, done 은 다 올린 것
 */
export type UploadState = 'waiting' | 'sending' | 'held' | 'failed' | 'stopped' | 'done';

export class Upload {
  readonly id = newId('u');
  state = $state<UploadState>('stopped');
  /** 올린 만큼. 0 에서 1 */
  part = $state(0);
  /** 올리지 못한 까닭 */
  why = $state('');
  /** 다시 시도할 수 있는지 */
  again = $state(true);
  tries = 0;
  timer: ReturnType<typeof setTimeout> | undefined;
  abort: (() => void) | null = null;

  constructor(
    readonly owner: Owner,
    readonly file: File,
  ) {}
}

// 올리는 파일은 화면 바깥에 둔다. 다른 페이지로 옮겨 가도 이어서 올린다
class Uploads {
  list = $state.raw<Upload[]>([]);

  make(owner: Owner, file: File): Upload {
    const u = new Upload(owner, file);
    this.list = [...this.list, u];
    return u;
  }

  get(id: string): Upload | undefined {
    return this.list.find((u) => u.id === id);
  }

  /** 문서에 있고 아직 다 올리지 못한 것 */
  open(owner: Owner): Upload[] {
    return this.list.filter((u) => u.owner === owner && u.state !== 'stopped');
  }

  /** 문서에서 빠진 것은 멈추고 돌아온 것은 처음부터 올린다 */
  follow(owner: Owner, here: ReadonlySet<string>): void {
    for (const u of this.list) {
      if (u.owner !== owner || u.state === 'done') continue;
      if (!here.has(u.id)) this.#halt(u, 'stopped');
      else if (u.state === 'stopped') this.#queue(u);
    }
    this.#pump();
  }

  retry(u: Upload): void {
    u.tries = 0;
    this.#queue(u);
    this.#pump();
  }

  /** 연결이나 로그인이 돌아왔다 */
  resume(owner: Owner): void {
    for (const u of this.list) if (u.owner === owner && u.state === 'held') this.#queue(u);
    this.#pump();
  }

  /** 문서에 놓았거나 버린다 */
  forget(id: string): void {
    const u = this.get(id);
    if (!u) return;
    this.#halt(u, 'stopped');
    this.list = this.list.filter((x) => x !== u);
    this.#pump();
  }

  drop(owner: Owner): void {
    for (const u of this.list) if (u.owner === owner) this.#halt(u, 'stopped');
    this.list = this.list.filter((u) => u.owner !== owner);
    this.#pump();
  }

  #halt(u: Upload, state: UploadState): void {
    clearTimeout(u.timer);
    u.abort?.();
    u.abort = null;
    u.state = state;
  }

  #queue(u: Upload): void {
    clearTimeout(u.timer);
    u.state = 'waiting';
    u.part = 0;
    u.why = '';
    u.again = true;
  }

  #pump(): void {
    let busy = this.list.filter((u) => u.state === 'sending').length;
    for (const u of this.list) {
      if (busy >= AT_ONCE) return;
      if (u.state !== 'waiting') continue;
      busy += 1;
      this.#start(u);
    }
  }

  #start(u: Upload): void {
    u.state = 'sending';
    u.abort = send(
      u.file,
      (part) => (u.part = part),
      (sent) => {
        u.abort = null;
        void this.#end(u, sent);
      },
    );
  }

  async #end(u: Upload, sent: Sent): Promise<void> {
    if (sent.file) {
      u.state = 'done';
      u.part = 1;
      u.owner.uploaded(u.id, sent.file);
    } else if (sent.status === 401) {
      u.state = 'held';
      session.expire();
    } else if (sent.status === 0 || sent.status >= 500) {
      u.state = 'held';
      await network.check();
      // 그사이 멈췄거나 이미 다시 시작했다
      if ((u.state as UploadState) === 'held' && !network.down) this.#again(u);
    } else {
      u.state = 'failed';
      const big = sent.status === 413 || u.file.size > MAX_FILE;
      u.again = !big && sent.code !== 'file_empty';
      u.why = big ? '20MB 까지 올릴 수 있어요' : sent.code === 'file_empty' ? '빈 파일은 올릴 수 없어요' : '올리지 못했어요';
    }
    this.#pump();
  }

  #again(u: Upload): void {
    const wait = AGAIN[u.tries];
    if (wait === undefined) {
      u.state = 'failed';
      u.why = '올리지 못했어요';
      return;
    }
    u.tries += 1;
    u.timer = setTimeout(() => {
      if (u.state !== 'held') return;
      this.#queue(u);
      this.#pump();
    }, wait);
  }
}

export const uploads = new Uploads();
