const AGAIN = 3000;

// 서버까지 이어져 있는지. 끊기면 보던 화면은 그대로 두고 위를 덮는다
class Network {
  /** 기기가 인터넷에 이어져 있는지 */
  online = $state(navigator.onLine);
  /** 서버가 답하는지 */
  server = $state(true);
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    window.addEventListener('online', () => void this.check());
    window.addEventListener('offline', () => (this.online = false));
  }

  get down(): boolean {
    return !this.online || !this.server;
  }

  /** 브라우저의 값은 늦을 수 있어 서버에 직접 물어본다 */
  async check(): Promise<void> {
    clearTimeout(this.#timer);
    try {
      this.server = (await fetch('/api/health', { cache: 'no-store' })).ok;
      this.online = true;
    } catch {
      this.online = navigator.onLine;
      this.server = !this.online;
    }
    if (!this.server) this.#timer = setTimeout(() => void this.check(), AGAIN);
  }
}

export const network = new Network();
