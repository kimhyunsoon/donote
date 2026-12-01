interface Handlers {
  /** 놓일 자리의 가로 좌표 */
  onmove: (x: number) => void;
  /** 이 열 다음에 놓는다. null 은 맨 앞, undefined 는 놓지 않음 */
  onend: (after: string | null | undefined) => void;
}

const START = 5;

/** 열 머리를 누른 때부터 놓을 때까지 */
export function dragCol(e: PointerEvent, head: HTMLElement, id: string, on: Handlers): void {
  const target = e.currentTarget as HTMLElement;
  const from = { x: e.clientX, y: e.clientY };
  let active = false;
  let after: string | null | undefined;

  function move(m: PointerEvent): void {
    if (!active && Math.hypot(m.clientX - from.x, m.clientY - from.y) < START) return;
    active = true;
    const cols = [...head.querySelectorAll<HTMLElement>('[data-col]')];
    after = null;
    let x = cols[0]?.getBoundingClientRect().left ?? 0;
    for (const el of cols) {
      const r = el.getBoundingClientRect();
      if (m.clientX < r.left + r.width / 2) break;
      after = el.dataset.col ?? null;
      x = r.right;
    }
    on.onmove(x);
  }

  function stop(): void {
    target.removeEventListener('pointermove', move);
    target.removeEventListener('pointerup', up);
    target.removeEventListener('pointercancel', cancel);
    window.removeEventListener('keydown', key, true);
  }

  function up(): void {
    stop();
    on.onend(active && after !== id ? after : undefined);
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

  target.setPointerCapture(e.pointerId);
  target.addEventListener('pointermove', move);
  target.addEventListener('pointerup', up);
  target.addEventListener('pointercancel', cancel);
  window.addEventListener('keydown', key, true);
}
