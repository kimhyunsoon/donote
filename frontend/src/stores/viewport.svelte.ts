// 화면 폭만 보고 틀을 정한다. 마우스와 터치 차이는 CSS 의 pointer 조건이 맡는다
function media(query: string, onChange: (matches: boolean) => void): boolean {
  const m = window.matchMedia(query);
  m.addEventListener('change', () => onChange(m.matches));
  return m.matches;
}

class Viewport {
  desktop = $state(false);
  /** 본문 폭(720)보다 넓어 넓게 보기가 쓸모 있다 */
  roomy = $state(false);

  constructor() {
    this.desktop = media('(min-width: 1024px)', (v) => (this.desktop = v));
    this.roomy = media('(min-width: 720.02px)', (v) => (this.roomy = v));
  }
}

export const viewport = new Viewport();
