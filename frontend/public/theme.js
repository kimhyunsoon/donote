// 첫 화면이 다른 색으로 깜빡이지 않게 화면보다 먼저 읽는다
(function () {
  var theme = 'light';
  try {
    if (localStorage.getItem('theme') === 'dark') theme = 'dark';
  } catch {
    // 저장소를 못 쓰면 라이트로 연다
  }
  document.documentElement.dataset.theme = theme;
  var meta = document.querySelector('meta[name="theme-color"]');
  if (meta) meta.content = theme === 'dark' ? '#282828' : '#ffffff';
})();
