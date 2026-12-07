// 손가락으로 꾹 누르면 그 자리의 메뉴를 띄운다. 마우스와 펜, 글 칸 안의 글 고르기는 그대로 둔다
import { HOLD, WOBBLE } from '../edit/drag';

/** 누른 것 안에서 손가락이 놓인 자리. 누른 것이 스크롤로 옮겨 가도 따라간다 */
export interface Press<T> {
  what: T;
  el: HTMLElement;
  point: () => DOMRect;
}

interface Options<T> {
  /** 꾹 누를 수 있는 것과 그 요소. 아니면 null */
  find: (target: Element) => { what: T; el: HTMLElement } | null;
  onhold: (press: Press<T>) => void;
}

/** 누른 범위를 칠하기 시작할 때. 바로 칠하면 스크롤을 시작할 때마다 깜박인다 */
const SHOW = HOLD - 250;

/** 안쪽에서 먼저 맡은 누름은 바깥이 다시 맡지 않는다 */
const claimed = new WeakSet<Event>();

/** 꾹 누른 뒤 손을 떼며 오는 누름은 원래 링크나 단추로 가지 않는다 */
function swallowClick(): void {
  const eat = (e: MouseEvent): void => {
    e.preventDefault();
    e.stopPropagation();
    done();
  };
  const done = (): void => {
    window.removeEventListener('click', eat, true);
    window.removeEventListener('pointerdown', done, true);
    clearTimeout(timer);
  };
  const timer = setTimeout(done, 800);
  window.addEventListener('click', eat, true);
  window.addEventListener('pointerdown', done, true);
}

export function pointIn(el: HTMLElement, x: number, y: number): () => DOMRect {
  const r = el.getBoundingClientRect();
  const dx = x - r.left;
  const dy = y - r.top;
  return () => {
    const now = el.getBoundingClientRect();
    return new DOMRect(now.left + dx, now.top + dy, 0, 0);
  };
}

/** 초점이 있는 글 칸 안인지 */
function writing(t: HTMLElement): boolean {
  const at = document.activeElement;
  return at instanceof HTMLElement && at.isContentEditable && at.contains(t);
}

export function hold<T>(node: HTMLElement, options: Options<T>): { update: (o: Options<T>) => void; destroy: () => void } {
  let opts = options;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let shown: ReturnType<typeof setTimeout> | undefined;
  let start: { id: number; x: number; y: number } | null = null;
  /** 칠하고 있는 범위 */
  let marked: HTMLElement | null = null;
  /** 손가락으로 눌러 맡은 것. 기기의 메뉴를 막는 데 쓴다 */
  let touched = false;

  function stop(): void {
    clearTimeout(timer);
    clearTimeout(shown);
    timer = undefined;
    marked?.classList.remove('pressing');
    marked = null;
    start = null;
    window.removeEventListener('scroll', stop, true);
  }

  function down(e: PointerEvent): void {
    touched = e.pointerType === 'touch';
    if (!touched || !e.isPrimary || claimed.has(e)) return;
    const t = e.target as Element;
    // 쓰고 있는 글 칸 안의 꾹 누르기는 글 고르기다
    if (t instanceof HTMLElement && t.isContentEditable && writing(t)) return;
    const got = opts.find(t);
    if (!got) return;
    claimed.add(e);
    stop();
    start = { id: e.pointerId, x: e.clientX, y: e.clientY };
    const { x, y } = start;
    window.addEventListener('scroll', stop, true);
    shown = setTimeout(() => {
      marked = got.el;
      marked.classList.add('pressing');
    }, SHOW);
    timer = setTimeout(() => {
      stop();
      if (!got.el.isConnected) return;
      // 메뉴가 떠 있는 동안 칠한 채 둔다. 지우는 것은 메뉴(Popover 의 mark)다
      got.el.classList.add('pressed');
      navigator.vibrate?.(10);
      swallowClick();
      opts.onhold({ what: got.what, el: got.el, point: pointIn(got.el, x, y) });
    }, HOLD);
  }

  function move(e: PointerEvent): void {
    if (start?.id === e.pointerId && Math.hypot(e.clientX - start.x, e.clientY - start.y) > WOBBLE) stop();
  }

  function end(e: PointerEvent): void {
    if (start?.id === e.pointerId) stop();
  }

  function menu(e: MouseEvent): void {
    const t = e.target as Element;
    if (touched && !(t instanceof HTMLElement && t.isContentEditable && writing(t)) && opts.find(t)) e.preventDefault();
  }

  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', end);
  node.addEventListener('pointercancel', end);
  node.addEventListener('contextmenu', menu);
  return {
    update: (o) => (opts = o),
    destroy: () => {
      stop();
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', end);
      node.removeEventListener('pointercancel', end);
      node.removeEventListener('contextmenu', menu);
    },
  };
}
