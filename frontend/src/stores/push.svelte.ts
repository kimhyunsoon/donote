import { ApiError, api } from '../lib/api';
import { desktop, inDesktop } from '../lib/desktop';
import { load as loadStored, save as saveStored } from '../lib/storage';
import { toast } from './toast.svelte';

/** 이 PC 의 데스크톱 앱이 윈도우 알림을 띄우는지 */
const DESKTOP_KEY = 'donote.desktop.notify';

/** unsupported 는 이 브라우저에서, server 는 서버에서 할 수 없는 것. desktop 은 데스크톱 앱이 켜져 있을 때 알리는 것 */
type State = 'checking' | 'on' | 'off' | 'blocked' | 'unsupported' | 'install' | 'server' | 'desktop';

function bytesOf(key: string): Uint8Array<ArrayBuffer> {
  const text = atob((key + '='.repeat((4 - (key.length % 4)) % 4)).replace(/-/g, '+').replace(/_/g, '/'));
  const out = new Uint8Array(new ArrayBuffer(text.length));
  for (let i = 0; i < text.length; i++) out[i] = text.charCodeAt(i);
  return out;
}

const supported = (): boolean => 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
const apple = (): boolean => /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);

const sameKey = (a: ArrayBuffer | null | undefined, b: Uint8Array): boolean => {
  const x = a ? new Uint8Array(a) : null;
  return x !== null && x.length === b.length && x.every((v, i) => v === b[i]);
};

async function current(): Promise<PushSubscription | null> {
  if (!supported()) return null;
  const reg = await navigator.serviceWorker.getRegistration();
  return (await reg?.pushManager.getSubscription()) ?? null;
}

// 이 기기의 알림. 구독은 브라우저에 하나이고 서버에는 로그인한 사용자의 것으로 적는다
class Push {
  state = $state<State>('checking');
  /** 데스크톱 앱에서 윈도우 알림을 띄운다. 꺼도 화면 안의 알림과 다른 기기의 푸시는 그대로다 */
  desktopOn = $state(loadStored(DESKTOP_KEY, true));
  /** 켜는 중 */
  turning = $state(false);
  #endpoint: string | null = null;

  /** 켤 수 있는데 꺼 두었다. 막혔거나 설치가 필요하거나 지원하지 않으면 아니다 */
  get muted(): boolean {
    return this.state === 'off' || (this.state === 'desktop' && !this.desktopOn);
  }

  /** 켠다. 권한을 물어야 하므로 누름 안에서 부른다. 켜지 못하면 까닭 */
  async turnOn(): Promise<string> {
    if (this.state === 'desktop') {
      this.setDesktop(true);
      return '';
    }
    if (this.turning) return '';
    this.turning = true;
    try {
      return await this.enable();
    } finally {
      this.turning = false;
    }
  }

  /** 켜고 결과를 알린다 */
  async unmute(): Promise<void> {
    const why = await this.turnOn();
    toast.show(why === '' ? '이 기기로 알림을 보내 드려요.' : why);
  }

  /** 로그인한 뒤에 부른다. 켜 두었으면 이 사용자의 것으로 다시 적는다 */
  async load(): Promise<void> {
    // 데스크톱 앱은 웹 푸시를 받지 않고 앱이 알린다. 새 창으로 연 화면은 알리지 않는다
    if (inDesktop()) {
      this.state = (await desktop.front()) === undefined ? 'unsupported' : 'desktop';
      return;
    }
    if (!supported()) {
      this.state = apple() ? 'install' : 'unsupported';
      return;
    }
    try {
      const { key } = await api<{ key: string | null }>('/api/push');
      if (key === null) {
        this.state = 'server';
        return;
      }
      const sub = await current();
      if (!sub) {
        this.state = Notification.permission === 'denied' ? 'blocked' : 'off';
        return;
      }
      // 서버의 열쇠가 바뀌면 앞의 구독으로는 받을 수 없다
      if (!sameKey(sub.options.applicationServerKey, bytesOf(key))) await this.#subscribe(key);
      else await this.#save(sub);
    } catch (e) {
      if (!(e instanceof ApiError)) throw e;
    }
  }

  async #save(sub: PushSubscription): Promise<void> {
    await api('/api/push', { method: 'POST', body: JSON.stringify(sub.toJSON()) });
    this.#endpoint = sub.endpoint;
    this.state = 'on';
  }

  async #subscribe(key: string): Promise<void> {
    await navigator.serviceWorker.register('/sw.js');
    const reg = await navigator.serviceWorker.ready;
    await (await reg.pushManager.getSubscription())?.unsubscribe();
    const sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: bytesOf(key) });
    await this.#save(sub);
  }

  setDesktop(on: boolean): void {
    this.desktopOn = on;
    saveStored(DESKTOP_KEY, on);
  }

  /** 켜지 못하면 까닭 */
  async enable(): Promise<string> {
    if (Notification.permission !== 'granted' && (await Notification.requestPermission()) !== 'granted') {
      this.state = Notification.permission === 'denied' ? 'blocked' : 'off';
      return '알림을 허용해야 켤 수 있어요.';
    }
    try {
      const { key } = await api<{ key: string | null }>('/api/push');
      if (key === null) return '지금은 알림을 보낼 수 없어요.';
      await this.#subscribe(key);
      return '';
    } catch (e) {
      if (e instanceof ApiError) return e.message;
      return '이 기기에서 알림을 켜지 못했어요.';
    }
  }

  async disable(): Promise<void> {
    const sub = await current();
    if (sub) {
      await api('/api/push', { method: 'DELETE', body: JSON.stringify({ endpoint: sub.endpoint }) });
      await sub.unsubscribe();
    }
    this.#endpoint = null;
    this.state = 'off';
  }

  /** 로그아웃. 이 기기로 이 사용자의 알림이 오지 않게 한다 */
  async forget(): Promise<void> {
    if (this.state === 'on') await this.disable().catch(() => undefined);
    this.#endpoint = null;
    this.state = 'checking';
  }

  /** 데스크톱 앱이 앞에 있을 때 봤다. 어느 기기에도 푸시하지 않는다 */
  seenEverywhere(id: number): void {
    void api(`/api/notices/${id}/seen`, { method: 'POST', body: JSON.stringify({ all: true }) }).catch(() => undefined);
  }

  /** 화면에서 봤다. 이 기기에는 푸시하지 않는다 */
  seen(id: number): void {
    if (this.#endpoint === null) return;
    void api(`/api/notices/${id}/seen`, { method: 'POST', body: JSON.stringify({ endpoint: this.#endpoint }) }).catch(() => undefined);
  }
}

export const push = new Push();
