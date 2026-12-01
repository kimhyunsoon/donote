export type Theme = 'light' | 'dark';

export function currentTheme(): Theme {
  return document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
}

// 저장된 값은 public/theme.js 가 화면보다 먼저 읽는다
export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
  const meta = document.querySelector<HTMLMetaElement>('meta[name="theme-color"]');
  if (meta) meta.content = theme === 'dark' ? '#282828' : '#ffffff';
  try {
    localStorage.setItem('theme', theme);
  } catch {
    // 저장하지 못해도 지금 화면에는 적용된다
  }
}
