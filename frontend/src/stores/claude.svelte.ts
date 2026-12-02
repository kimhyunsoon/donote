import { ApiError, api } from '../lib/api';

/** off 는 이 서버가 요청을 처리하지 않게 둔 것 */
export type ClaudeState = 'ready' | 'login' | 'unreachable' | 'off';

/** 화면을 보는 동안 다시 확인하는 사이 */
const EVERY = 10 * 60_000;
/** 타이머가 조금 일찍 와도 그 차례에 확인한다 */
const LATE = 5_000;

const WARNINGS: Partial<Record<ClaudeState, string>> = {
  login: 'Claude 를 쓸 수 없어요. 다시 로그인이 필요해요',
  unreachable: '지금은 Claude 에 연결할 수 없어요',
};

// Claude 를 쓸 수 있는지. 쓸 수 없으면 닫을 때까지 토스트로 알리고, 닫은 것은 새로 고치면 잊는다
class Claude {
  /** 아직 모르면 null */
  state = $state<ClaudeState | null>(null);
  /** 마지막 확인이 서버에 닿지 못했다 */
  failed = $state(false);
  #closed = $state(false);
  #at = 0;
  #seq = 0;
  #timer: ReturnType<typeof setInterval> | undefined;

  /** 토스트의 문구. 띄우지 않으면 빈 글 */
  readonly warning = $derived(this.#closed || this.state === null ? '' : (WARNINGS[this.state] ?? ''));

  async check(): Promise<void> {
    const seq = ++this.#seq;
    this.#at = Date.now();
    try {
      const { state } = await api<{ state: ClaudeState }>('/api/claude');
      if (seq !== this.#seq) return;
      // 다시 쓸 수 있게 되면 다음에 쓸 수 없을 때 또 알린다
      if (!(state in WARNINGS)) this.#closed = false;
      this.state = state;
      this.failed = false;
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
      // 서버에 닿지 못한 것은 Claude 의 상태가 아니다
      if (seq === this.#seq) this.failed = true;
    }
  }

  start(): void {
    this.stop();
    void this.check();
    this.#timer = setInterval(() => this.wake(), EVERY);
  }

  /** 화면으로 돌아왔다. 확인한 지 오래면 다시 본다 */
  wake(): void {
    if (this.#timer !== undefined && document.visibilityState === 'visible' && Date.now() - this.#at >= EVERY - LATE) void this.check();
  }

  stop(): void {
    clearInterval(this.#timer);
    this.#timer = undefined;
    this.#seq += 1;
    this.state = null;
    this.failed = false;
    this.#closed = false;
  }

  close(): void {
    this.#closed = true;
  }
}

export const claude = new Claude();
