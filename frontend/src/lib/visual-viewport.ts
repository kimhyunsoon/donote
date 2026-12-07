// 키보드가 올라오면 보이는 영역만 줄어든다. 그 위치와 높이를 CSS 변수로 내보내 화면 틀과 시트, 떠 있는 층이 따라가게 한다
import { layer } from './layer';

const KEY = 'donote.keyboard';
const MARGIN = 24;

/** 마지막으로 본 화면 자판의 높이. 처음이면 0 */
let keyboard = ((): number => {
  try {
    return Number(localStorage.getItem(KEY)) || 0;
  } catch {
    return 0;
  }
})();

/** 자판이 없을 때의 보이는 높이. iOS 설치 앱은 자판이 오르면 innerHeight 도 줄어 그것과 견줄 수 없다 */
let tallest = 0;
let wide = 0;

function measure(): number {
  const vv = window.visualViewport;
  // 확대한 화면은 자판과 견줄 수 없다
  if (!vv || Math.abs(vv.scale - 1) > 0.01) return 0;
  // 화면을 돌리면 다시 잰다
  if (vv.width !== wide) {
    wide = vv.width;
    tallest = 0;
  }
  tallest = Math.max(tallest, vv.height, document.documentElement.clientHeight);
  return tallest - vv.height;
}

/** 지금 떠 있는 화면 자판의 높이. 없으면 0 */
export function keyboardHeight(): number {
  const h = measure();
  return h > 120 ? h : 0;
}

/** 화면 자판이 떠 있는지 */
export function keyboardUp(): boolean {
  return measure() > 120;
}

/** 글을 쓰면 화면 자판이 오르는 칸인지 */
export function typing(el: Element | null): el is HTMLElement {
  return el instanceof HTMLElement && (el.isContentEditable || el.matches('textarea, input:not([type=checkbox], [type=radio], [type=button], [type=range], [type=file])'));
}

/** 커서 자리. 고른 곳이 없으면 칸의 자리 */
function caretRect(el: HTMLElement): DOMRect {
  const s = document.getSelection();
  if (s?.rangeCount && el.contains(s.anchorNode)) {
    const r = s.getRangeAt(0);
    const box = r.getBoundingClientRect();
    if (box.height) return box;
    const first = r.getClientRects()[0];
    if (first?.height) return first;
  }
  return el.getBoundingClientRect();
}

/** 스크롤 칸 안의 글 칸이 bottom 위에 보이게 그 칸을 스크롤한다 */
function reveal(el: HTMLElement, lower: number, bottom: number, smooth = false): void {
  const box = el.closest<HTMLElement>('[data-scroll]');
  if (!box) return;
  const over = lower - (bottom - MARGIN);
  if (over > 0) box.scrollBy({ top: over, behavior: smooth ? 'smooth' : 'instant' });
}

/** 손가락으로 끌었을 때 스크롤될 칸이 있는지 */
function scrolls(start: Element | null): boolean {
  for (let n = start; n && n !== document.body && n !== document.documentElement; n = n.parentElement) {
    const cs = getComputedStyle(n);
    if (/(auto|scroll)/.test(cs.overflowY) && n.scrollHeight > n.clientHeight + 1) return true;
    if (/(auto|scroll)/.test(cs.overflowX) && n.scrollWidth > n.clientWidth + 1) return true;
  }
  return false;
}

export function trackVisualViewport(): () => void {
  const vv = window.visualViewport;
  const root = document.documentElement;
  if (!vv) return () => {};
  let up = keyboardUp();
  let tap = { y: 0, at: 0 };
  /** 자판이 오르기를 기다리는 동안 */
  let rising: ReturnType<typeof setTimeout> | undefined;

  // 자판이 떠 있는 동안 문서 높이를 보이는 높이로 묶는다. 그러면 초점이 다른 줄로 옮겨 가도 iOS 가 문서를 밀 공간이 없다
  // 안드로이드 크롬은 문서를 밀지 않으므로 묶지 않는다
  const webkit = 'ongesturestart' in window;
  const hold = (h: number | null): void => {
    if (h === null || !webkit) {
      root.classList.remove('held');
      root.style.removeProperty('--doc-height');
      return;
    }
    root.style.setProperty('--doc-height', `${h}px`);
    root.classList.add('held');
  };

  const update = (): void => {
    root.style.setProperty('--vv-top', `${vv.offsetTop}px`);
    root.style.setProperty('--vv-height', `${vv.height}px`);
    const now = keyboardUp();
    root.classList.toggle('kb', now);
    if (now) {
      clearTimeout(rising);
      rising = undefined;
      hold(vv.height);
      if (window.scrollY !== 0) window.scrollTo(0, 0);
    } else if (rising === undefined) hold(null);
    if (now && !up) {
      const seen = measure();
      if (seen < tallest * 0.75) {
        keyboard = seen;
        try {
          localStorage.setItem(KEY, String(Math.round(keyboard)));
        } catch {
          // 기억하지 못해도 다음에 자판이 오를 때 다시 잰다
        }
      }
      // 안드로이드 크롬은 쓰는 줄을 스스로 보이게 한다. 그 뒤에도 가려 있을 때만(iOS) 올린다
      const el = document.activeElement;
      if (typing(el)) setTimeout(() => document.activeElement === el && reveal(el, caretRect(el).bottom, layer().getBoundingClientRect().bottom, true), 350);
    }
    up = now;
  };

  // 자판이 오르기 전에 쓰는 줄을 자판 위로 올려 두면 iOS 가 화면 전체를 밀어 올리지 않는다.
  // 안드로이드 크롬은 자판이 오른 뒤 쓰는 줄을 스스로 한 번에 옮기므로 미리 옮기면 두 번 움직인다
  const focus = (e: FocusEvent): void => {
    const el = e.target as Element;
    if (!webkit || up || keyboard === 0 || !typing(el)) return;
    const box = caretRect(el);
    const tapped = performance.now() - tap.at < 800;
    const lower = tapped ? Math.min(box.bottom, tap.y + 32) : box.bottom;
    const area = layer().getBoundingClientRect();
    // 자판이 오르는 동안에도 문서를 밀지 못하게 미리 묶는다. 묶는 동안 본문 끝에 빈 곳이 생겨 마지막 줄도 올릴 수 있다
    hold(vv.height - keyboard);
    reveal(el, lower, area.bottom - keyboard);
    // 자판이 오르면 iOS 는 쓰는 줄을 자판 위 영역의 가운데로 옮겼다가, 묶어 둔 문서 높이에 막혀 돌아온다.
    // 미리 그 가운데까지 스크롤해 두면 옮길 거리가 없다
    const middle = tapped ? tap.y : (box.top + box.bottom) / 2;
    const center = area.top + (area.height - keyboard) / 2;
    const scroller = el.closest<HTMLElement>('[data-scroll]');
    if (scroller && middle > center) scroller.scrollBy({ top: middle - center, behavior: 'instant' });
    // 자판이 오르지 않으면(바깥 자판) 푼다
    clearTimeout(rising);
    rising = setTimeout(() => {
      rising = undefined;
      if (!keyboardUp()) hold(null);
    }, 1500);
  };

  // 스크롤될 칸이 없는 곳을 끌면 iOS 는 문서 전체를 밀어 화면 틀이 출렁인다. 그런 끌기는 막는다
  let free = true;
  const down = (e: TouchEvent): void => {
    const t = e.target as Element;
    free = e.touches.length > 1 || typing(t) || !!t.closest?.('[contenteditable]') || scrolls(t);
    tap = { y: e.touches[0]?.clientY ?? 0, at: performance.now() };
  };
  const move = (e: TouchEvent): void => {
    if (!free && e.cancelable) e.preventDefault();
  };

  update();
  vv.addEventListener('resize', update);
  vv.addEventListener('scroll', update);
  document.addEventListener('focusin', focus);
  document.addEventListener('touchstart', down, { passive: true, capture: true });
  document.addEventListener('touchmove', move, { passive: false });
  return () => {
    vv.removeEventListener('resize', update);
    vv.removeEventListener('scroll', update);
    document.removeEventListener('focusin', focus);
    document.removeEventListener('touchstart', down, { capture: true });
    document.removeEventListener('touchmove', move);
    clearTimeout(rising);
    hold(null);
    root.classList.remove('kb');
    root.style.removeProperty('--vv-top');
    root.style.removeProperty('--vv-height');
  };
}
