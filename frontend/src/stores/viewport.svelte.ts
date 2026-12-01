// 화면 폭만 보고 틀을 정한다. 마우스와 터치 차이는 CSS 의 pointer 조건이 맡는다
function media(query: string, onChange: (matches: boolean) => void): boolean {
  const m = window.matchMedia(query);
  m.addEventListener('change', () => onChange(m.matches));
  return m.matches;
}

class Viewport {
  desktop = $state(false);

  constructor() {
    this.desktop = media('(min-width: 1024px)', (v) => (this.desktop = v));
  }
}

export const viewport = new Viewport();
