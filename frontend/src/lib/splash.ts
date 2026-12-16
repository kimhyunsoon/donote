/** index.html 의 시작 화면을 걷고 가장자리 터치 막기를 푼다. 여러 번 불러도 된다 */
export function hideSplash(): void {
  document.documentElement.classList.remove('booting');
  const el = document.getElementById('splash');
  if (!el || el.classList.contains('gone')) return;
  el.classList.add('gone');
  const remove = (): void => el.remove();
  el.addEventListener('transitionend', remove, { once: true });
  setTimeout(remove, 300);
}
