// 데스크톱 앱 안에서 돌 때 앱을 부른다. 브라우저에서는 아무것도 하지 않는다

interface Internals {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
  metadata?: { currentWindow?: { label?: string } };
}

const internals = (): Internals | undefined => (window as Window & { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

/** 데스크톱 앱의 창 안이다. 앱이 새 창으로 연 화면도 포함한다 */
export const inDesktop = (): boolean => internals() !== undefined;

/** 알림을 앱에 넘기는 주 창이다. 새 창으로 연 화면은 웹처럼 돈다 */
export const desktopMain = (): boolean => internals()?.metadata?.currentWindow?.label === 'main';

/** 앱이 스스로 새 버전을 받는다. 리눅스 앱은 이 기기에서 빌드해 깔아 받지 않는다 */
export const desktopUpdates = (): boolean => inDesktop() && !(/Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent));

/** 앱이 거절하거나 그런 명령이 없는 옛 앱이면 undefined */
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T | undefined> {
  const tauri = internals();
  if (!tauri) return undefined;
  try {
    return (await tauri.invoke(cmd, args)) as T;
  } catch {
    return undefined;
  }
}

export const desktop = {
  /** 창이 보이고 초점이 있고 사용자가 자리에 있다 */
  front: () => call<boolean>('desktop_front'),
  /** 앞에 있지 않을 때만 OS 알림을 띄우고 띄웠는지 돌려준다. id 가 없으면 누를 때 첫 화면으로 간다 */
  notify: (id: number | null, title: string, body: string) => call<boolean>('desktop_notify', { id, title, body }),
  badge: (count: number) => call<null>('desktop_badge', { count }),
  autostart: () => call<boolean>('desktop_autostart'),
  /** 바뀐 뒤의 값 */
  setAutostart: (on: boolean) => call<boolean>('desktop_set_autostart', { on }),
  openFile: (id: number) => call<null>('desktop_open_file', { id }),
  openFolder: (id: number) => call<null>('desktop_open_folder', { id }),
  /** 지금 앱의 버전 */
  version: () => call<string>('desktop_version'),
  /** 새 버전을 찾아 앱의 창으로 알리거나 묻는다 */
  checkUpdate: () => call<null>('desktop_check_update'),
};

type Platform = 'windows' | 'macos';

const INSTALLERS: Record<Platform, { file: string; info: string }> = {
  windows: { file: '/desktop/donote-setup.exe', info: '/desktop/latest.json' },
  macos: { file: '/desktop/donote.dmg', info: '/desktop/latest-macos.json' },
};

interface UAData {
  platform?: string;
  mobile?: boolean;
  getHighEntropyValues?: (hints: string[]) => Promise<{ architecture?: string }>;
}

/** 데스크톱 앱을 받을 수 있는 OS 의 브라우저면 그 OS. 맥 앱은 Apple Silicon 용이다 */
async function installPlatform(): Promise<Platform | undefined> {
  if (inDesktop()) return undefined;
  const ua = (navigator as Navigator & { userAgentData?: UAData }).userAgentData;
  if (ua?.mobile) return undefined;
  if (ua?.platform === 'Windows' || /Windows NT/.test(navigator.userAgent)) return 'windows';
  // 아이패드 사파리도 맥 UA 를 내므로 터치 화면이면 뺀다
  const mac = ua?.platform === 'macOS' || (/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints <= 1);
  if (!mac) return undefined;
  // 크롬 계열은 CPU 를 알려 주어 인텔 맥이면 뺀다. 사파리는 알 수 없어 보인다
  try {
    const arch = (await ua?.getHighEntropyValues?.(['architecture']))?.architecture;
    if (arch === 'x86') return undefined;
  } catch {
    // CPU 를 모르면 보인다
  }
  return 'macos';
}

let platform: Platform | undefined;

/** 받을 수 있는 설치 파일의 버전. 지원하지 않는 OS 이거나 아직 올린 것이 없으면 undefined */
export async function installerVersion(): Promise<string | undefined> {
  platform = await installPlatform();
  if (!platform) return undefined;
  try {
    const res = await fetch(INSTALLERS[platform].info, { cache: 'no-cache' });
    if (!res.ok) return undefined;
    const info = (await res.json()) as { version?: unknown };
    return typeof info.version === 'string' && /^\d+\.\d+\.\d+$/.test(info.version) ? info.version : undefined;
  } catch {
    return undefined;
  }
}

/** 설치 파일을 받는다 */
export function downloadInstaller(): void {
  if (!platform) return;
  const a = document.createElement('a');
  a.href = INSTALLERS[platform].file;
  a.download = '';
  a.click();
}
