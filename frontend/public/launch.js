// iOS 홈 화면 앱으로 켠 첫 문서는 주소의 # 만 바뀌어도 문서를 통째로 다시 불러오고, 다시 불러온 문서도 그렇다.
// 스크립트로 옮겨 가서 연 문서는 그렇지 않으므로 켤 때 한 번 옮겨 간다
(function () {
  if (navigator.standalone !== true) return;
  if (/(^\?|&)hop(&|$)/.test(location.search)) {
    history.replaceState(history.state, '', location.pathname + location.hash);
    return;
  }
  location.replace(location.pathname + '?hop' + location.hash);
})();
