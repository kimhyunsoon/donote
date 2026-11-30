// 화면 폭만 보고 틀을 정한다. 마우스와 터치 차이는 CSS 의 pointer 조건이 맡는다
function media(query: string, onChange: (matches: boolean) => void): boolean {
  const m = window.matchMedia(query);
  m.addEventListener('change', () => onChange(m.matches));
  return m.matches;
}

class Viewport {
  desktop = $state(false);
  /** 대화 칸까지 나란히 놓을 수 있는 폭 */
  wide = $state(false);

  constructor() {
    this.desktop = media('(min-width: 1024px)', (v) => (this.desktop = v));
    this.wide = media('(min-width: 1280px)', (v) => (this.wide = v));
  }
}

export const viewport = new Viewport();
