// 연결이 없을 때 보이는 화면만 보관한다. 문서는 항상 서버의 최신 내용을 본다
const CACHE = 'offline-1';
const FILES = ['/offline.html', '/offline.css', '/offline.js', '/theme.js', '/logo-mark.svg'];

self.addEventListener('install', (event) => {
  self.skipWaiting();
  event.waitUntil(caches.open(CACHE).then((c) => c.addAll(FILES)));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k))))
      .then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (event) => {
  const { request } = event;
  const url = new URL(request.url);
  if (request.mode === 'navigate') {
    event.respondWith(fetch(request).catch(() => caches.match('/offline.html').then((r) => r ?? Response.error())));
  } else if (url.origin === location.origin && FILES.includes(url.pathname)) {
    event.respondWith(fetch(request).catch(() => caches.match(url.pathname).then((r) => r ?? Response.error())));
  }
});

function badge(n) {
  if (!('setAppBadge' in self.navigator) || typeof n !== 'number') return Promise.resolve();
  return (n > 0 ? self.navigator.setAppBadge(n) : self.navigator.clearAppBadge()).catch(() => {});
}

self.addEventListener('push', (event) => {
  let data = {};
  try {
    data = event.data?.json() ?? {};
  } catch {
    // 읽을 수 없는 글이어도 알림은 보여야 한다
  }
  event.waitUntil(
    Promise.all([
      self.registration.showNotification(data.title ?? 'donote', {
        body: data.body ?? '',
        icon: '/icons/icon-192.png',
        tag: data.id ? `notice-${data.id}` : undefined,
        data: { id: data.id ?? null },
      }),
      badge(data.unread),
    ]),
  );
});

self.addEventListener('notificationclick', (event) => {
  event.notification.close();
  const id = event.notification.data?.id;
  const hash = id ? `#/notice/${id}` : '#/';
  event.waitUntil(
    (async () => {
      const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
      const open = windows.find((w) => w.visibilityState === 'visible') ?? windows[0];
      if (!open) {
        await self.clients.openWindow(`/${hash}`);
        return;
      }
      await open.focus().catch(() => {});
      // 설치한 앱에서는 navigate 가 되지 않아 화면이 옮겨 간다
      open.postMessage({ open: hash });
    })(),
  );
});

// 브라우저가 구독을 바꾸면 새 것을 적는다
self.addEventListener('pushsubscriptionchange', (event) => {
  event.waitUntil(
    (async () => {
      const key = event.oldSubscription?.options.applicationServerKey;
      const sub = event.newSubscription ?? (key && (await self.registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key })));
      if (!sub) return;
      await fetch('/api/push', {
        method: 'POST',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(sub.toJSON()),
      });
    })(),
  );
});
