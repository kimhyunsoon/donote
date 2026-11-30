// 키보드가 올라오면 보이는 영역만 줄어든다. 그 위치와 높이를 CSS 변수로 내보내 시트가 따라가게 한다
export function trackVisualViewport(): () => void {
  const vv = window.visualViewport;
  const root = document.documentElement;
  if (!vv) return () => {};
  const update = (): void => {
    root.style.setProperty('--vv-top', `${vv.offsetTop}px`);
    root.style.setProperty('--vv-height', `${vv.height}px`);
  };
  update();
  vv.addEventListener('resize', update);
  vv.addEventListener('scroll', update);
  return () => {
    vv.removeEventListener('resize', update);
    vv.removeEventListener('scroll', update);
    root.style.removeProperty('--vv-top');
    root.style.removeProperty('--vv-height');
  };
}
