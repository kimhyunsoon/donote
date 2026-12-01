function scrollerOf(el: HTMLElement): HTMLElement | null {
  for (let n = el.parentElement; n; n = n.parentElement) {
    if (/auto|scroll/.test(getComputedStyle(n).overflowY)) return n;
  }
  return null;
}

/** 목록이 바뀌어도 보던 줄이 화면에서 움직이지 않게 한다. 바뀐 뒤에 돌려준 것을 부른다 */
export function keepPlace(list: HTMLElement): () => void {
  const scroller = scrollerOf(list);
  if (!scroller) return () => {};
  const box = scroller.getBoundingClientRect();
  // 긴 표에서는 보던 행을 지킨다
  const lines = [...list.children].flatMap((el) => {
    const rows = [...el.querySelectorAll('[data-row]')];
    return rows.length > 0 ? rows : [el];
  });
  const seen = lines.flatMap((el) => {
    const r = el.getBoundingClientRect();
    return r.bottom > box.top && r.top < box.bottom ? [{ el, top: r.top }] : [];
  });
  const focused = seen.find((s) => s.el.contains(document.activeElement));
  // 맨 위를 보고 있으면 위에 들어온 것도 보인다
  if (scroller.scrollTop === 0 && !focused) return () => {};
  // 브라우저가 따로 맞추면 두 번 움직인다
  scroller.style.overflowAnchor = 'none';
  return () => {
    const moved = (s: { el: Element; top: number }): number => s.el.getBoundingClientRect().top - s.top;
    let by = 0;
    if (focused?.el.isConnected) by = moved(focused);
    else {
      // 자리를 옮긴 줄이 있어도 나머지를 따른다
      const counts = new Map<number, number>();
      let most = 0;
      for (const s of seen) {
        if (!s.el.isConnected) continue;
        const d = moved(s);
        const n = (counts.get(Math.round(d)) ?? 0) + 1;
        counts.set(Math.round(d), n);
        if (n > most) [most, by] = [n, d];
      }
    }
    if (by !== 0) scroller.scrollTop += by;
    requestAnimationFrame(() => (scroller.style.overflowAnchor = ''));
  };
}
