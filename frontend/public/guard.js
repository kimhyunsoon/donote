// 앱 스크립트를 받지 못했거나 앱이 뜨기 전에 멈추면 흰 화면에 머물지 않게 한 번 새로 고치고 서버 로그에 남긴다.
// 앱 묶음 파일이 돌지 않은 때라 이 파일은 따로 둔다
(function () {
  var KEY = 'donote.guard.reload';
  /** 문서를 읽고 이만큼(ms) 보인 뒤에도 앱이 뜨지 않았으면 멈춘 것으로 본다 */
  var WAIT = 4000;
  /** 이 시간(ms) 안에는 한 번만 새로 고친다 */
  var WINDOW = 60000;
  var failed = '';

  // 스크립트와 스타일을 받지 못한 오류는 위로 올라오지 않아 잡는 단계에서 본다
  window.addEventListener(
    'error',
    function (e) {
      var t = e.target;
      if (!t || t === window || (t.tagName !== 'SCRIPT' && t.tagName !== 'LINK')) return;
      var name = (t.src || t.href || '').split('/').pop();
      if (name && failed.indexOf(name) < 0) failed = failed ? failed + ' ' + name : name;
    },
    true,
  );

  function app() {
    if ('__TAURI_INTERNALS__' in window) return 'desktop';
    var standalone = navigator.standalone === true || matchMedia('(display-mode: standalone)').matches;
    return standalone ? 'installed' : 'browser';
  }

  function check() {
    if (window.donoteReady) return;
    if (document.visibilityState !== 'visible') {
      document.addEventListener('visibilitychange', function again() {
        if (document.visibilityState !== 'visible') return;
        document.removeEventListener('visibilitychange', again);
        setTimeout(check, WAIT);
      });
      return;
    }
    var reload = false;
    try {
      var last = Number(sessionStorage.getItem(KEY));
      reload = !(Date.now() - last < WINDOW);
      if (reload) sessionStorage.setItem(KEY, String(Date.now()));
    } catch (_) {
      // 막아 둘 수 없으면 되풀이할 수 있어 새로 고치지 않는다
      reload = false;
    }
    var entry = { kind: 'stuck', failed: failed, reload: reload, nodes: document.getElementsByTagName('*').length, app: app(), up: Math.round(performance.now() / 1000) };
    var sent = fetch('/api/diag', {
      method: 'POST',
      credentials: 'same-origin',
      keepalive: true,
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ entries: [entry] }),
    }).catch(function () {});
    if (!reload) return;
    // 기록이 가기를 잠깐 기다리되 늦어도 새로 고친다
    var done = false;
    function go() {
      if (done) return;
      done = true;
      location.reload();
    }
    sent.then(go);
    setTimeout(go, 1000);
  }

  window.addEventListener('load', function () {
    setTimeout(check, WAIT);
  });
})();
