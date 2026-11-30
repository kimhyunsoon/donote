const NEAR = 80;

/** 안의 내용이 늘어나면 맨 아래를 따라간다. 위를 읽고 있으면 그대로 둔다 */
export function followBottom(scroller: HTMLElement, content: HTMLElement): { jump: () => void; stop: () => void } {
  let following = true;
  const jump = (): void => {
    following = true;
    scroller.scrollTop = scroller.scrollHeight;
  };
  const onscroll = (): void => {
    following = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < NEAR;
  };
  const sizes = new ResizeObserver(() => {
    if (following) scroller.scrollTop = scroller.scrollHeight;
  });
  sizes.observe(content);
  sizes.observe(scroller);
  scroller.addEventListener('scroll', onscroll, { passive: true });
  return {
    jump,
    stop: () => {
      sizes.disconnect();
      scroller.removeEventListener('scroll', onscroll);
    },
  };
}
