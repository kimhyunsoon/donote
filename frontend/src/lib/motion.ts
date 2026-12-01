import type { TransitionConfig } from 'svelte/transition';

const still = matchMedia('(prefers-reduced-motion: reduce)');

/** tokens.css 의 길이(ms). 움직임을 줄인 화면에서는 0 */
export function duration(token: '--t-fast' | '--t' | '--t-slow'): number {
  if (still.matches) return 0;
  const v = getComputedStyle(document.documentElement).getPropertyValue(token).trim();
  return parseFloat(v) * (v.endsWith('ms') ? 1 : 1000) || 0;
}

const easeOut = (t: number): number => 1 - (1 - t) ** 3;

/** 아래에서 올라와 나타나고 그리로 사라진다 */
export function rise(_: Element, { by = 10 }: { by?: number } = {}): TransitionConfig {
  return {
    duration: duration('--t'),
    easing: easeOut,
    css: (t, u) => `opacity:${t};transform:translateY(${u * by}px)`,
  };
}

/** 높이가 펴지며 나타나고 접히며 사라진다 */
export function unfold(node: Element): TransitionConfig {
  const height = (node as HTMLElement).offsetHeight;
  return {
    duration: duration('--t'),
    easing: easeOut,
    css: (t) => `overflow:hidden;height:${t * height}px;opacity:${t}`,
  };
}
