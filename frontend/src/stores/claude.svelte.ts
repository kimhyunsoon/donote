import { ApiError, api } from '../lib/api';

/** off 는 이 서버가 요청을 처리하지 않게 둔 것 */
export type ClaudeState = 'ready' | 'login' | 'unreachable' | 'off';

/** 화면을 보는 동안 다시 확인하는 사이 */
const EVERY = 10 * 60_000;
/** 타이머가 조금 일찍 와도 그 차례에 확인한다 */
const LATE = 5_000;

/** 쓸 수 없는 상태 */
const BLOCKED: readonly ClaudeState[] = ['login', 'unreachable'];

// Claude 를 쓸 수 있는지. 쓸 수 없으면 AI 버튼에 표시하고 요청하는 곳을 숨긴다
class Claude {
  /** 아직 모르면 null */
  state = $state<ClaudeState | null>(null);
  /** 마지막 확인이 서버에 닿지 못했다 */
  failed = $state(false);
  #at = 0;
  #seq = 0;
  #timer: ReturnType<typeof setInterval> | undefined;

  /** 쓸 수 없다. 아직 모르면 false */
  readonly blocked = $derived(this.state !== null && BLOCKED.includes(this.state));

  async check(): Promise<void> {
    const seq = ++this.#seq;
    this.#at = Date.now();
    try {
      const { state } = await api<{ state: ClaudeState }>('/api/claude');
      if (seq !== this.#seq) return;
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
  }
}

export const claude = new Claude();
