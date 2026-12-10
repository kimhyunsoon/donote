// 윈도우 데스크톱 앱 안에서 돌 때 앱을 부른다. 브라우저에서는 아무것도 하지 않는다

interface Internals {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
  metadata?: { currentWindow?: { label?: string } };
}

const internals = (): Internals | undefined => (window as Window & { __TAURI_INTERNALS__?: Internals }).__TAURI_INTERNALS__;

/** 데스크톱 앱의 창 안이다. 앱이 새 창으로 연 화면도 포함한다 */
export const inDesktop = (): boolean => internals() !== undefined;

/** 알림을 앱에 넘기는 주 창이다. 새 창으로 연 화면은 웹처럼 돈다 */
export const desktopMain = (): boolean => internals()?.metadata?.currentWindow?.label === 'main';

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
  /** 앞에 있지 않을 때만 윈도우 알림을 띄우고 띄웠는지 돌려준다. id 가 없으면 누를 때 첫 화면으로 간다 */
  notify: (id: number | null, title: string, body: string) => call<boolean>('desktop_notify', { id, title, body }),
  badge: (count: number) => call<null>('desktop_badge', { count }),
  autostart: () => call<boolean>('desktop_autostart'),
  /** 바뀐 뒤의 값 */
  setAutostart: (on: boolean) => call<boolean>('desktop_set_autostart', { on }),
  openFile: (id: number) => call<null>('desktop_open_file', { id }),
  openFolder: (id: number) => call<null>('desktop_open_folder', { id }),
};
