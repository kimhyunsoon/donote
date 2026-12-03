import type { TransitionConfig } from 'svelte/transition';
import { layer, within } from './layer';

const still = matchMedia('(prefers-reduced-motion: reduce)');

type Length = '--t-fast' | '--t' | '--t-slow' | '--t-lit';

function token(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim();
}

/** tokens.css 의 길이(ms). 움직임을 줄여도 그대로다 */
export function length(name: Length): number {
  const v = token(name);
  return parseFloat(v) * (v.endsWith('ms') ? 1 : 1000) || 0;
}

/** tokens.css 의 길이(ms). 움직임을 줄인 화면에서는 0 */
export function duration(name: '--t-fast' | '--t' | '--t-slow'): number {
  return still.matches ? 0 : length(name);
}

/** tokens.css 의 속도 곡선 */
export function easing(name: '--ease' | '--ease-in'): string {
  return token(name) || 'ease';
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

/** 그 자리에서 옅어지며 나타난다 */
export function fade(_: Element): TransitionConfig {
  return { duration: duration('--t'), easing: easeOut, css: (t) => `opacity:${t}` };
}

let drawn = false;

/** 다른 페이지나 홈으로 가면 본문이 옅게 나타난다. 앱을 처음 그릴 때는 그대로다. in:arrive|global 로 쓴다 */
export function arrive(node: Element): TransitionConfig {
  if (!drawn) {
    drawn = true;
    return { duration: 0 };
  }
  return fade(node);
}

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** 사라지는 모습만 남기는 복사본. host 가 없으면 화면의 자리(at)에 그린다 */
function ghost(el: HTMLElement, at: Box, host: HTMLElement | null): HTMLElement {
  const into = host ?? layer();
  // DOMRect 는 펼쳐도 값이 옮겨지지 않아 하나씩 옮긴다
  const spot = host ? at : { width: at.width, height: at.height, ...within(into, at.left, at.top) };
  const copy = el.cloneNode(true) as HTMLElement;
  copy.inert = true;
  copy.setAttribute('aria-hidden', 'true');
  copy.removeAttribute('id');
  for (const n of copy.querySelectorAll('[id]')) n.removeAttribute('id');
  for (const k of Object.keys(copy.dataset)) delete copy.dataset[k];
  copy.classList.add('trace');
  copy.style.setProperty('position', 'absolute');
  copy.style.setProperty('left', `${spot.left}px`);
  copy.style.setProperty('top', `${spot.top}px`);
  copy.style.setProperty('width', `${spot.width}px`);
  copy.style.setProperty('height', `${spot.height}px`);
  into.append(copy);
  copy.scrollTop = el.scrollTop;
  return copy;
}

/**
 * 메뉴와 창이 닫힐 때. out:leave|global 로 쓴다.
 * 닫히는 동안 부품을 살려 두면 초점이 늦게 돌아와 그사이 친 키를 잃는다. 그래서 실제 칸은 바로 지우고 복사본만 사라지게 한다
 */
export function leave(node: Element, { by = 8, dim = false, scale = 0.97 }: { by?: number; dim?: boolean; scale?: number } = {}): TransitionConfig {
  const ms = duration('--t');
  const el = node as HTMLElement;
  if (ms === 0 || !el.isConnected) return { duration: 0 };
  const shade = dim ? document.body.appendChild(document.createElement('div')) : null;
  if (shade) shade.className = 'trace shade';
  const copy = ghost(el, el.getBoundingClientRect(), null);
  // 나타날 때와 같은 곡선으로 사라져야 닫힘이 굼떠 보이지 않는다
  const how = { duration: ms, easing: easing('--ease'), fill: 'forwards' as const };
  shade?.animate([{ opacity: 1 }, { opacity: 0 }], how);
  void copy
    .animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: `translateY(${by}px) scale(${scale})` }], how)
    .finished.catch(() => undefined)
    .finally(() => {
      copy.remove();
      shade?.remove();
    });
  return { duration: 0 };
}

/** 갑자기 바뀐 자리를 옛 자리에서 옮겨 가게 한다. dy 는 옛 자리 - 새 자리 */
export function glide(el: Element, dy: number): void {
  if (Math.abs(dy) < 1 || duration('--t') === 0) return;
  el.animate([{ transform: `translateY(${dy}px)` }, { transform: 'none' }], { duration: duration('--t'), easing: easing('--ease'), composite: 'add' });
}

const touching = new WeakMap<Element, ReturnType<typeof setTimeout>>();

/** 다른 곳에서 바뀐 블럭과 행을 잠시 옅게 비춘다 */
export function touch(el: Element | null | undefined): void {
  if (!el || duration('--t') === 0 || el.classList.contains('lit')) return;
  clearTimeout(touching.get(el));
  el.classList.remove('touched');
  void (el as HTMLElement).offsetWidth;
  el.classList.add('touched');
  // 그사이 lit 이 덮으면 끝났다는 알림이 오지 않으므로 길이로 끝낸다
  touching.set(
    el,
    setTimeout(() => el.classList.remove('touched'), length('--t-lit')),
  );
}

/** 자리를 옮기는 움직임이 끝났을 때의 위쪽 끝 */
export function settledTop(el: Element): number {
  const t = getComputedStyle(el).transform;
  return el.getBoundingClientRect().top - (t === 'none' ? 0 : new DOMMatrixReadOnly(t).m42);
}

const playing = new WeakMap<Element, Animation>();

interface Spot extends Box {
  el: HTMLElement;
  /** 화면 안에 있었는지 */
  seen: boolean;
}

function spots(list: HTMLElement, attr: string, screen: boolean): Map<string, Spot> {
  const box = screen ? { left: 0, top: 0 } : list.getBoundingClientRect();
  const out = new Map<string, Spot>();
  for (const el of list.querySelectorAll<HTMLElement>(`[${attr}]`)) {
    const key = el.getAttribute(attr);
    if (key === null || out.has(key)) continue;
    const r = el.getBoundingClientRect();
    out.set(key, { el, left: r.left - box.left, top: r.top - box.top, width: r.width, height: r.height, seen: r.bottom > 0 && r.top < innerHeight });
  }
  return out;
}

/**
 * 자리 바꾸기. 바뀌기 전에 불러 자리를 재고, 바뀐 뒤에 돌려준 것을 부른다.
 * 자리는 목록 안의 좌표로 재므로 그사이 화면을 굴려도 튀지 않는다.
 * 키(attr 의 값)가 같으면 다른 칸에 새로 그려져도 옛 자리에서 온다.
 * enter 는 새로 생긴 것을 옅게 띄우고, exit 는 없어진 것을 그 자리에서 옅게 지운다.
 * screen 이면 화면의 좌표로 잰다. 아래에 붙어 위로 자라는 창처럼 목록째 움직이는 곳에 쓴다
 */
export function flip(
  list: HTMLElement,
  attr: string,
  { enter = false, exit = false, screen = false }: { enter?: boolean; exit?: boolean; screen?: boolean } = {},
): () => void {
  if (duration('--t-slow') === 0) return () => {};
  const before = spots(list, attr, screen);
  return () => {
    if (!list.isConnected) return;
    const after = spots(list, attr, screen);
    const curve = easing('--ease');
    for (const [key, now] of after) {
      const was = before.get(key);
      // 화면 밖에서 화면 밖으로 가는 것은 움직이지 않는다
      if (!now.seen && !was?.seen) continue;
      if (!was) {
        if (enter) now.el.animate([{ opacity: 0, transform: 'translateY(6px)' }, { opacity: 1, transform: 'none' }], { duration: duration('--t'), easing: curve });
        continue;
      }
      const dx = was.left - now.left;
      const dy = was.top - now.top;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
      playing.get(now.el)?.cancel();
      playing.set(now.el, now.el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], { duration: duration('--t-slow'), easing: curve }));
    }
    if (!exit) return;
    const host = screen || getComputedStyle(list).position === 'static' ? null : list;
    const box = screen ? { left: 0, top: 0 } : list.getBoundingClientRect();
    for (const [key, was] of before) {
      if (after.has(key) || was.el.isConnected || !was.seen) continue;
      const at = host ? was : { ...was, left: was.left + box.left, top: was.top + box.top };
      const copy = ghost(was.el, at, host);
      void copy
        .animate([{ opacity: 1 }, { opacity: 0 }], { duration: duration('--t'), easing: easing('--ease'), fill: 'forwards' })
        .finished.catch(() => undefined)
        .finally(() => copy.remove());
    }
  };
}
