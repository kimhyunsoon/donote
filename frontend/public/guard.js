// 앱 스크립트를 받지 못했거나 앱이 뜨기 전에 멈추면 흰 화면에 머물지 않게 한 번 새로 고친다.
// 앱 묶음 파일이 돌지 않은 때라 이 파일은 따로 둔다
(function () {
  var KEY = 'donote.guard.reload';
  /** 문서를 읽고 이만큼(ms) 보인 뒤에도 앱이 뜨지 않았으면 멈춘 것으로 본다 */
  var WAIT = 4000;
  /** 이 시간(ms) 안에는 한 번만 새로 고친다 */
  var WINDOW = 60000;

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
    try {
      var last = Number(sessionStorage.getItem(KEY));
      if (Date.now() - last < WINDOW) return;
      sessionStorage.setItem(KEY, String(Date.now()));
    } catch (_) {
      // 막아 둘 수 없으면 되풀이할 수 있어 새로 고치지 않는다
      return;
    }
    location.reload();
  }

  window.addEventListener('load', function () {
    setTimeout(check, WAIT);
  });
})();
