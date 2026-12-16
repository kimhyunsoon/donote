import './styles';
import { mount } from 'svelte';
import App from './App.svelte';
import { startDiag } from './lib/diag';
import { listenEscape } from './lib/escape';
import { shareToken, startSharing } from './lib/share';
import { hideSplash } from './lib/splash';
import { listenDownloads } from './stores/downloads.svelte';
import { pages } from './stores/pages.svelte';
import { session } from './stores/session.svelte';
import ShareApp from './share/ShareApp.svelte';

// 켤 때 걸린 시간의 한 구간(앱 스크립트가 돌기 시작한 때)
performance.mark('donote-main');
const target = document.getElementById('app')!;
const token = shareToken(location.hash);
listenDownloads();
if (token === null) {
  startDiag({ loading: () => session.state === 'checking', dirty: () => pages.dirty });
  listenEscape();
  mount(App, { target });
} else {
  startSharing(token);
  mount(ShareApp, { target, props: { token } });
  hideSplash();
  // 같은 공유 안의 페이지는 공유 화면이 바꾸고, 다른 주소는 새로 연다
  window.addEventListener('hashchange', () => {
    if (shareToken(location.hash) !== token) location.reload();
  });
}

// 앱이 떴음을 guard.js 에 알린다
(window as Window & { donoteReady?: boolean }).donoteReady = true;

// iOS 는 touch-action 과 viewport 를 두고도 핀치로 화면을 확대한다
for (const type of ['gesturestart', 'gesturechange']) {
  document.addEventListener(type, (e) => e.preventDefault(), { passive: false });
}

// 홈 화면 설치용. 개발 서버에서는 새로고침을 방해하지 않게 등록하지 않는다
if (import.meta.env.PROD && 'serviceWorker' in navigator) {
  void navigator.serviceWorker.register('/sw.js');
}

// 알림을 눌러 이 화면으로 돌아왔다
navigator.serviceWorker?.addEventListener('message', (e: MessageEvent<{ open?: unknown }>) => {
  const { open } = e.data;
  if (typeof open === 'string' && /^#\/(notice\/\d+)?$/.test(open)) location.hash = open;
});
