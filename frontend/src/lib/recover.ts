// 다시 보인 뒤 앱 화면이 비어 있으면 새로 고친다(iOS 가 숨은 앱의 화면을 그리지 못하고 남기는 때가 있다)

/** 다시 보인 뒤 빈 화면을 보는 때(ms) */
const CHECK = 3000;
/** 이 시간(ms) 안에는 두 번까지만 새로 고친다 */
const RELOAD_WINDOW = 60_000;
const RELOADS = 2;
const RELOAD_KEY = 'donote.recover.reloads';

export interface RecoverHooks {
  /** 로그인을 확인하는 중이라 화면이 비어 있어도 된다 */
  loading: () => boolean;
  /** 보내지 못한 글이 있어 새로 고치면 잃는다 */
  dirty: () => boolean;
}

/** 앱 화면이 비었다. 뿌리가 비었거나 셸, 로그인, 연결 없음 화면이 없거나 크기가 없다 */
function blank(): boolean {
  const root = document.getElementById('app');
  if (!root || root.childElementCount === 0) return true;
  const shell = root.querySelector('.shell, main, form, .screen');
  if (!shell) return true;
  const r = shell.getBoundingClientRect();
  return r.width === 0 || r.height === 0;
}

function reloadsNow(): number[] {
  try {
    const list: unknown = JSON.parse(sessionStorage.getItem(RELOAD_KEY) ?? '[]');
    return Array.isArray(list) ? list.filter((t): t is number => typeof t === 'number' && Date.now() - t < RELOAD_WINDOW) : [];
  } catch {
    return [];
  }
}

function recover(hooks: RecoverHooks): void {
  if (hooks.loading() || hooks.dirty() || !blank()) return;
  const list = reloadsNow();
  if (list.length >= RELOADS) return;
  try {
    sessionStorage.setItem(RELOAD_KEY, JSON.stringify([...list, Date.now()]));
  } catch {
    // 막아 둘 수 없으면 되풀이할 수 있어 새로 고치지 않는다
    return;
  }
  location.reload();
}

export function watchBlank(hooks: RecoverHooks): void {
  let check: ReturnType<typeof setTimeout> | undefined;
  document.addEventListener('visibilitychange', () => {
    clearTimeout(check);
    if (document.visibilityState === 'visible') check = setTimeout(() => recover(hooks), CHECK);
  });
}
