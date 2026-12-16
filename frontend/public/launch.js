// iOS 홈 화면 앱으로 켠 첫 문서는 주소의 # 만 바뀌어도 문서를 통째로 다시 불러오고, 다시 불러온 문서도 그렇다.
// 스크립트로 옮겨 가서 연 문서는 그렇지 않으므로 켤 때 한 번 옮겨 간다
(function () {
  if (navigator.standalone !== true) return;
  var KEY = 'donote.launch.hop';
  if (/(^\?|&)hop(&|$)/.test(location.search)) {
    history.replaceState(history.state, '', location.pathname + location.hash);
    // 옮겨 가기 전 문서가 쓴 시간을 시작 기록(lib/diag.ts)이 더한다
    try {
      var at = Number(sessionStorage.getItem(KEY));
      sessionStorage.removeItem(KEY);
      if (at > 0) window.donoteHop = Math.round(performance.timeOrigin - at);
    } catch (_) {
      // 저장소를 못 쓰면 그 시간만 빠진다
    }
    return;
  }
  try {
    sessionStorage.setItem(KEY, String(performance.timeOrigin));
  } catch (_) {
    // 저장소를 못 쓰면 그 시간만 빠진다
  }
  location.replace(location.pathname + '?hop' + location.hash);
})();
