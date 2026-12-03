import { untrack } from 'svelte';
import { flip } from './motion';

/**
 * 목록이 바뀌면 항목이 옛 자리에서 옮겨 가고, 생긴 것은 옅게 오고 없어진 것은 그 자리에서 옅어진다.
 * 비어 있던 목록이 처음 채워질 때는 움직이지 않는다. 컴포넌트를 만들 때 부른다.
 * attr 은 항목마다 다른 값을 가진 속성이고, change 는 목록을 바꾸는 상태를 읽는다. screen 은 flip 과 같다
 */
export function follow(root: () => HTMLElement | undefined, attr: string, change: () => unknown, { screen = false }: { screen?: boolean } = {}): void {
  let play: (() => void) | null = null;
  $effect.pre(() => {
    change();
    untrack(() => {
      const el = root();
      if (el?.querySelector(`[${attr}]`)) play = flip(el, attr, { enter: true, exit: true, screen });
    });
  });
  $effect(() => {
    change();
    untrack(() => {
      play?.();
      play = null;
    });
  });
}
