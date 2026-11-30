// 최소 서비스워커: 홈 화면 설치 조건만 채운다
self.addEventListener('install', () => {
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(self.clients.claim());
});

// 문서는 항상 서버의 최신 내용을 보므로 캐시하지 않는다
self.addEventListener('fetch', () => {});
