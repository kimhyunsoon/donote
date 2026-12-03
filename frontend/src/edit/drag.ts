import { layer } from '../lib/layer';

/** 놓일 자리를 보이는 선 */
export interface Drop {
  ids: readonly string[];
  y: number;
  /** 손가락으로 끄는 중 */
  touch?: boolean;
}

interface Handlers {
  onmove: (drop: Drop) => void;
  /** 이 블럭 다음에 놓는다. null 은 맨 앞, undefined 는 놓지 않음 */
  onend: (after: string | null | undefined) => void;
}

/** 이 높이에 놓으면 어느 블럭이나 행 다음인지. null 은 맨 앞 */
export function placeAt(body: HTMLElement, y: number, what: 'block' | 'row' = 'block'): { after: string | null; line: number } {
  const top = body.getBoundingClientRect().top;
  const rows = [...body.querySelectorAll<HTMLElement>(`:scope > [data-${what}]`)];
  let after: string | null = null;
  let line = 0;
  for (const el of rows) {
    const r = el.getBoundingClientRect();
    if (y < r.top + r.height / 2) break;
    after = el.dataset[what] ?? null;
    line = r.bottom - top;
  }
  if (after === null && rows[0]) line = rows[0].getBoundingClientRect().top - top;
  return { after, line };
}

/** 위아래 가장자리에서 화면을 굴릴 만큼. 굴리는 칸 밖과 화면 자판, 떠 있는 아래 막대에 가린 곳은 가장자리에 넣지 않는다 */
export function rollBy(y: number, scroller?: HTMLElement | null): number {
  const view = layer().getBoundingClientRect();
  let top = view.top;
  let bottom = view.bottom;
  if (scroller) {
    const r = scroller.getBoundingClientRect();
    top = Math.max(top, r.top);
    bottom = Math.min(bottom, r.bottom);
  }
  const dock = document.querySelector('[data-bottom]:not(.away) .dock')?.getBoundingClientRect().top;
  if (dock !== undefined) bottom = Math.min(bottom, dock);
  return (y < top + EDGE ? y - (top + EDGE) : y > bottom - EDGE ? y - (bottom - EDGE) : 0) / 5;
}

const START = 5;
const EDGE = 70;
/** 터치는 이만큼 누르고 있어야 끌기가 시작된다. 그사이 움직이거나 떼면 끌지 않는다 */
export const HOLD = 350;
/** 누르는 동안 이만큼은 손이 흔들려도 된다 */
export const WOBBLE = 8;

/** 손잡이를 누른 때부터 놓을 때까지 */
export function dragBlock(e: PointerEvent, body: HTMLElement, ids: readonly string[], on: Handlers, what: 'block' | 'row' = 'block'): void {
  const grip = e.currentTarget as HTMLElement;
  const scroller = body.closest<HTMLElement>('[data-scroll]');
  const from = { x: e.clientX, y: e.clientY };
  const touch = e.pointerType === 'touch';
  let y = e.clientY;
  let active = false;
  let after: string | null | undefined;
  let frame = 0;
  const timer = touch ? setTimeout(begin, HOLD) : undefined;

  function begin(): void {
    if (touch) navigator.vibrate?.(10);
    active = true;
    frame = requestAnimationFrame(roll);
    find();
  }

  function find(): void {
    const at = placeAt(body, y, what);
    after = at.after;
    on.onmove({ ids, y: at.line, touch });
  }

  // 위아래 가장자리에서는 화면을 굴린다
  function roll(): void {
    frame = requestAnimationFrame(roll);
    const by = rollBy(y, scroller);
    if (by === 0 || !scroller) return;
    scroller.scrollBy(0, by);
    find();
  }

  function move(m: PointerEvent): void {
    y = m.clientY;
    if (!active) {
      const far = Math.hypot(m.clientX - from.x, m.clientY - from.y);
      if (touch && far > WOBBLE) cancel();
      if (touch || far < START) return;
      begin();
    }
    find();
  }

  function stop(): void {
    clearTimeout(timer);
    cancelAnimationFrame(frame);
    grip.removeEventListener('pointermove', move);
    grip.removeEventListener('pointerup', up);
    grip.removeEventListener('pointercancel', cancel);
    window.removeEventListener('keydown', key, true);
  }

  function up(): void {
    stop();
    on.onend(active && !(after != null && ids.includes(after)) ? after : undefined);
  }

  function cancel(): void {
    stop();
    on.onend(undefined);
  }

  function key(k: KeyboardEvent): void {
    if (k.key !== 'Escape' || !active) return;
    k.preventDefault();
    k.stopPropagation();
    cancel();
  }

  grip.setPointerCapture(e.pointerId);
  grip.addEventListener('pointermove', move);
  grip.addEventListener('pointerup', up);
  grip.addEventListener('pointercancel', cancel);
  window.addEventListener('keydown', key, true);
}
