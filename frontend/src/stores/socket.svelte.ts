import { ApiError, api } from '../lib/api';
import { TAB } from '../lib/tab';
import { network } from './network.svelte';
import { notices } from './notices.svelte';
import { pensieve } from './pensieve.svelte';
import { session, type Me } from './session.svelte';
import { sync, type Notice } from './sync.svelte';

/** 서버는 30초마다 글을 보낸다. 이만큼 조용하면 끊긴 것으로 본다 */
const SILENT = 40_000;
/** 끊긴 동안 다시 읽는 간격 */
const POLL = 30_000;
/** 잇는 중에 멈추는 브라우저가 있다 */
const CONNECT = 8_000;
const AGAIN = [1000, 2000, 4000, 8000, 15_000, 30_000];
/** 서버가 로그인이 끝났다며 끊었다 */
const SIGNED_OUT = 4401;

// 다른 곳의 변경을 받는 연결. 끊겨도 편집과 저장은 그대로 된다
class Socket {
  #on = false;
  #ws: WebSocket | null = null;
  /** 이어져서 서버의 글을 받았는지 */
  #live = false;
  #heard = 0;
  #tries = 0;
  #watch: ReturnType<typeof setTimeout> | undefined;
  #again: ReturnType<typeof setTimeout> | undefined;
  #poll: ReturnType<typeof setInterval> | undefined;

  start(): void {
    if (this.#on) return;
    this.#on = true;
    this.#tries = 0;
    this.#poll = setInterval(() => {
      if (!this.#live && !network.down && document.visibilityState === 'visible') sync.all();
    }, POLL);
    this.#connect();
  }

  stop(): void {
    this.#on = false;
    clearInterval(this.#poll);
    clearTimeout(this.#again);
    this.#drop();
    sync.clear();
  }

  /** 연결이 돌아왔거나 화면으로 돌아왔다 */
  wake(): void {
    if (!this.#on) return;
    if (this.#live && Date.now() - this.#heard < SILENT) return;
    if (this.#ws && !this.#live && this.#heard === 0) return;
    this.#tries = 0;
    this.#connect();
  }

  #drop(): void {
    clearTimeout(this.#watch);
    const ws = this.#ws;
    this.#ws = null;
    this.#live = false;
    this.#heard = 0;
    ws?.close();
  }

  #connect(): void {
    clearTimeout(this.#again);
    this.#again = undefined;
    this.#drop();
    // 서버가 답하면 wake 가 잇는다
    if (!this.#on || network.down) return;
    const ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}/api/socket?tab=${TAB}`);
    this.#ws = ws;
    this.#expect(CONNECT);
    ws.onmessage = (e: MessageEvent<unknown>) => {
      if (this.#ws === ws) this.#hear(String(e.data));
    };
    ws.onclose = (e) => {
      if (this.#ws === ws) void this.#lost(e.code);
    };
  }

  #expect(within: number): void {
    clearTimeout(this.#watch);
    this.#watch = setTimeout(() => void this.#lost(0), within);
  }

  #hear(text: string): void {
    this.#heard = Date.now();
    this.#expect(SILENT);
    if (!this.#live) {
      this.#live = true;
      this.#tries = 0;
      // 끊긴 동안 놓친 것
      sync.all();
    }
    const got = JSON.parse(text) as Partial<Notice> & { notice?: number; users?: true; pensieve?: string[] };
    if (got.pensieve !== undefined) pensieve.changed(got.pensieve);
    else if (got.page !== undefined) sync.notice(got as Notice);
    else if (got.notice !== undefined) {
      void notices.load(true);
      // 제안 알림이면 제안의 상태가 바뀌었다
      pensieve.proposalsChanged();
    }
    else if (got.users) {
      // 이름은 문서 밖에 있어 바뀌어도 페이지의 rev 가 같다
      void this.#ask();
      sync.all();
    }
  }

  async #lost(code: number): Promise<void> {
    const was = this.#live;
    this.#drop();
    // 거절된 까닭은 브라우저가 알려 주지 않아 로그인과 서버를 확인한다
    if (!was || code === SIGNED_OUT) await this.#ask();
    else void network.check();
    if (!this.#on || this.#ws || this.#again !== undefined) return;
    const wait = AGAIN[Math.min(this.#tries, AGAIN.length - 1)] as number;
    this.#tries += 1;
    // 여러 기기가 한꺼번에 다시 잇지 않게 흩는다
    this.#again = setTimeout(() => this.#connect(), wait * (0.8 + Math.random() * 0.4));
  }

  async #ask(): Promise<void> {
    try {
      session.enter(await api<Me>('/api/auth/me'));
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      if (e.status === 0 || e.status >= 500) await network.check();
    }
  }
}

export const socket = new Socket();
