// 시작 화면이 떠 있는 동안 화면 가장자리에서 시작한 터치를 막아 뒤로, 앞으로 가기 스와이프가 덜 일어나게 한다.
// iOS 판과 사파리 여부에 따라 막히지 않을 수 있다
(function () {
  var EDGE = 28;
  function block(e) {
    if (!document.documentElement.classList.contains('booting')) {
      document.removeEventListener('touchstart', block, { capture: true });
      return;
    }
    var t = e.touches[0];
    if (t && (t.clientX < EDGE || t.clientX > window.innerWidth - EDGE)) e.preventDefault();
  }
  document.documentElement.classList.add('booting');
  document.addEventListener('touchstart', block, { capture: true, passive: false });
})();
