try {
  const saved = localStorage.getItem('theme');
  if (saved === 'light' || saved === 'dark') document.documentElement.dataset.theme = saved;
} catch {
  // 저장소를 못 쓰면 시스템 테마를 따른다
}
