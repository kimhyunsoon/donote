interface Handlers {
  /** 다른 블럭까지 끌었다 */
  onpick: (anchor: string, head: string) => void;
  onend: () => void;
}

const EDGE = 70;

function rowsOf(body: HTMLElement): HTMLElement[] {
  return [...body.querySelectorAll<HTMLElement>(':scope > [data-block]')];
}

/** 이 높이에 있는 블럭. 사이나 바깥이면 가장 가까운 것 */
function blockAt(body: HTMLElement, y: number): string | null {
  let best: string | null = null;
  let gap = Infinity;
  for (const el of rowsOf(body)) {
    const r = el.getBoundingClientRect();
    const d = y < r.top ? r.top - y : y > r.bottom ? y - r.bottom : 0;
    if (d < gap) [best, gap] = [el.dataset.block ?? null, d];
  }
  return best;
}

/** 글을 누른 때부터 놓을 때까지. 다른 블럭으로 넘어가면 블럭을 고른다 */
export function dragPick(e: PointerEvent, body: HTMLElement, on: Handlers): void {
  const anchor = blockAt(body, e.clientY);
  if (anchor === null) return;
  const scroller = body.closest<HTMLElement>('[data-scroll]');
  const from = anchor;
  const id = e.pointerId;
  let y = e.clientY;
  let active = false;
  let frame = 0;

  function find(): void {
    const head = blockAt(body, y);
    if (head === null || (!active && head === from)) return;
    if (!active) {
      active = true;
      frame = requestAnimationFrame(roll);
    }
    on.onpick(from, head);
  }

  // 위아래 가장자리에서는 화면을 굴린다
  function roll(): void {
    frame = requestAnimationFrame(roll);
    const by = y < EDGE ? y - EDGE : y > innerHeight - EDGE ? y - (innerHeight - EDGE) : 0;
    if (by === 0 || !scroller) return;
    scroller.scrollBy(0, by / 5);
    find();
  }

  function move(m: PointerEvent): void {
    if (m.pointerId !== id) return;
    y = m.clientY;
    find();
    if (active) m.preventDefault();
  }

  function stop(): void {
    cancelAnimationFrame(frame);
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', stop);
    window.removeEventListener('pointercancel', stop);
    if (active) on.onend();
  }

  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', stop);
  window.addEventListener('pointercancel', stop);
}
