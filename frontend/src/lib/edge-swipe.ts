// 가장자리 좌우 스와이프로 뒤로, 앞으로 가기 (iOS 홈 화면 앱에는 기본 동작이 없다). 열린 창이 있으면 뒤로 가기 대신 그 창을 닫는다
import { closeTop } from './modal';

// 화면 안쪽에서 시작하는 스와이프는 목록과 표의 스크롤이 쓰므로 무시한다
const EDGE = 20;
const DISTANCE = 70;

export function edgeSwipe(): () => void {
  let edge: 'left' | 'right' | null = null;
  let startX = 0;
  let startY = 0;

  const onStart = (e: TouchEvent): void => {
    const t = e.touches[0];
    edge = null;
    // 블럭과 사진 크기의 손잡이는 끄는 자리이고, 시트 안은 쪽을 넘기는 자리다
    if (!t || (e.target as Element).closest?.('.grip, .rowgrip, .pull, [data-swipe]')) return;
    startX = t.clientX;
    startY = t.clientY;
    edge = startX <= EDGE ? 'left' : startX >= window.innerWidth - EDGE ? 'right' : null;
  };
  const onEnd = (e: TouchEvent): void => {
    const from = edge;
    edge = null;
    const t = e.changedTouches[0];
    if (from === null || !t) return;
    const dx = t.clientX - startX;
    const dy = t.clientY - startY;
    if (Math.abs(dx) < DISTANCE || Math.abs(dx) < Math.abs(dy) * 1.5) return;
    if (from === 'left' && dx > 0) {
      if (!closeTop()) history.back();
    }
    else if (from === 'right' && dx < 0) history.forward();
  };

  window.addEventListener('touchstart', onStart, { passive: true });
  window.addEventListener('touchend', onEnd, { passive: true });
  return () => {
    window.removeEventListener('touchstart', onStart);
    window.removeEventListener('touchend', onEnd);
  };
}
