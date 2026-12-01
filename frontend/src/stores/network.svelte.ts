// 기기가 인터넷에 이어져 있는지. 끊기면 보던 화면은 그대로 두고 위를 덮는다
class Network {
  online = $state(navigator.onLine);

  constructor() {
    window.addEventListener('online', () => void this.check());
    window.addEventListener('offline', () => (this.online = false));
  }

  /** 브라우저의 값은 늦을 수 있어 서버에 직접 물어본다 */
  async check(): Promise<void> {
    try {
      await fetch('/api/health', { cache: 'no-store' });
      this.online = true;
    } catch {
      this.online = navigator.onLine;
    }
  }
}

export const network = new Network();
