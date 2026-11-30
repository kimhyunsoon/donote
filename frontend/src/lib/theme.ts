export type ThemeMode = 'auto' | 'light' | 'dark';

export function currentTheme(): ThemeMode {
  const t = document.documentElement.dataset.theme;
  return t === 'light' || t === 'dark' ? t : 'auto';
}

// data-theme 속성으로 app.css 의 토큰을 바꾼다. 저장된 값은 public/theme.js 가 먼저 읽는다
export function applyTheme(mode: ThemeMode): void {
  const root = document.documentElement;
  if (mode === 'auto') delete root.dataset.theme;
  else root.dataset.theme = mode;
  try {
    if (mode === 'auto') localStorage.removeItem('theme');
    else localStorage.setItem('theme', mode);
  } catch {
    // 저장하지 못해도 지금 화면에는 적용된다
  }
}
