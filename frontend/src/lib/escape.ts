// Esc 는 초점을 둔 곳에서 한 단계씩 바깥으로 나가고, 더 나갈 곳이 없으면 초점을 푼다.
// 키를 받은 곳이 Esc 를 쓰지 않아 초점이 그대로면 여기서 푼다. 창과 팝업 안은 그쪽이 닫는다.

let before: Element | null = null;

export function listenEscape(): void {
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Escape') before = document.activeElement;
    },
    true,
  );
  window.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented) return;
    const el = document.activeElement;
    if (!(el instanceof HTMLElement) || el === document.body || el !== before) return;
    if (el.closest('dialog[open], .pop')) return;
    el.blur();
    getSelection()?.removeAllRanges();
  });
}
