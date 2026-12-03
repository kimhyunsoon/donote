// 떠 있는 창과 팝업을 두는 층. 화면 자판이 떠 있어도 보이는 영역과 같은 자리에 놓이므로,
// 그 안의 자리는 화면에서 잰 자리에서 이 층의 자리를 빼서 정한다
let el: HTMLElement | null = null;

export function layer(): HTMLElement {
  if (el?.isConnected) return el;
  el = document.createElement('div');
  el.className = 'layer';
  document.body.append(el);
  return el;
}

/** 본문 안에서 열어도 층에 놓는다. 옮긴 노드는 부모와 함께 지워지지 않아 직접 지운다 */
export function toLayer(node: HTMLElement): { destroy: () => void } {
  layer().append(node);
  return { destroy: () => node.remove() };
}

/** 화면의 자리를 host 안의 자리로 바꾼다. host 가 스크롤되면 그 안의 글과 함께 움직이는 자리다 */
export function within(host: HTMLElement, x: number, y: number): { left: number; top: number } {
  const box = host.getBoundingClientRect();
  return { left: x - box.left - host.clientLeft + host.scrollLeft, top: y - box.top - host.clientTop + host.scrollTop };
}

/** 지금 보이는 영역. 화면 자판과 아래 막대에 가린 곳은 뺀다 */
export function visible(): { top: number; bottom: number } {
  const box = layer().getBoundingClientRect();
  let bottom = box.bottom;
  for (const b of document.querySelectorAll('[data-bottom]:not(.away)')) bottom = Math.min(bottom, b.getBoundingClientRect().top);
  return { top: box.top, bottom };
}
