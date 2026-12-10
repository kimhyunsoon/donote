<script module lang="ts">
  /** 열린 순서. 겹쳐 열리면 나중 것부터 닫힌다 */
  const stack: HTMLElement[] = [];
  /** 꾹 누른 범위마다 그것을 칠해 둔 팝업의 수. 메뉴에서 이어 연 팝업도 같은 범위를 칠한다 */
  const marks = new Map<HTMLElement, number>();
</script>

<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { layer, visible, within } from '../lib/layer';
  import { leave } from '../lib/motion';
  import { keyboardHeight, typing } from '../lib/visual-viewport';

  interface Props {
    label: string;
    /** 이 칸의 아래에 붙는다. 자리가 모자라면 위에 붙는다 */
    anchor: HTMLElement;
    /** 있으면 칸 대신 이 자리(글 속 커서 등)에 붙는다 */
    point?: () => DOMRect | null;
    width?: number;
    /** end 면 오른쪽 끝을 붙은 칸의 오른쪽 끝에 맞춘다 */
    align?: 'start' | 'end';
    /** 글을 쓰는 중에 뜨면 초점을 가져가지 않는다 */
    focus?: boolean;
    /** 꾹 눌러 연 메뉴. 붙은 칸을 눌러도 닫히고, 닫는 누름은 그 자리의 것을 열지 않는다 */
    loose?: boolean;
    /** 꾹 누른 범위. 팝업이 닫히면 칠한 것을 지운다 */
    mark?: HTMLElement;
    onclose: () => void;
    children: Snippet;
  }
  let { label, anchor, point, width = 300, align = 'start', focus = true, loose = false, mark, onclose, children }: Props = $props();

  const GAP = 6;
  const EDGE = 12;

  // 안의 메뉴가 초점을 가져가기 전에 본다
  const before = document.activeElement;

  let root: HTMLElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);
  let height = $state(0);
  /** 커지고 작아지는 기준. 붙은 자리 쪽이다 */
  let origin = $state('50% 0');
  /** 위에 붙는지. 열 때 한 번 정하고 바꾸지 않는다 */
  let up: boolean | null = null;

  /**
   * 놓을 곳. 본문 글에 붙으면 그 스크롤 칸 안에 두어 스크롤할 때 글과 함께 움직이고,
   * 모달 안이면 모달 안에, 그 밖은 떠 있는 층에 둔다. 어느 쪽이든 조상의 transform 을 받지 않는다
   */
  function hostOf(): { el: HTMLElement; native: boolean } {
    const dialog = anchor.closest('dialog');
    if (dialog) return { el: dialog, native: false };
    const box = anchor.closest<HTMLElement>('[data-scroll]');
    if (box) {
      let pinned = false;
      for (let n = anchor.parentElement; n && n !== box; n = n.parentElement) {
        const p = getComputedStyle(n).position;
        if (p === 'fixed' || p === 'sticky') pinned = true;
      }
      if (!pinned) return { el: box, native: true };
    }
    return { el: layer(), native: false };
  }
  // svelte-ignore state_referenced_locally
  const host = hostOf();

  function spot(): DOMRect {
    return point?.() ?? anchor.getBoundingClientRect();
  }

  /** 곧 내려갈 화면 자판의 높이. 위아래는 자판이 내려간 뒤의 자리로 정한다 */
  let dropping = 0;

  /** 팝업이 들어갈 수 있는 곳. 화면 자판과 아래 막대, 놓인 칸 밖은 뺀다 */
  function frame(): { top: number; bottom: number } {
    const view = visible();
    if (host.native) {
      const box = host.el.getBoundingClientRect();
      view.top = Math.max(view.top, box.top);
      view.bottom = Math.min(view.bottom, box.bottom);
    }
    if (up === null && dropping > 0) {
      const bar = document.querySelector('[data-bottom].away')?.getBoundingClientRect().height ?? 0;
      view.bottom += dropping - bar;
    }
    return view;
  }

  function place(): void {
    // 붙은 자리가 옮겨 가는 동안에는 있던 곳에 둔다
    if (!root || !anchor.isConnected) return;
    const a = spot();
    const view = frame();
    const below = view.bottom - a.bottom - GAP - EDGE;
    const above = a.top - view.top - GAP - EDGE;
    const wanted = root.scrollHeight + 2;
    up ??= wanted > below && above > below;
    height = Math.max(120, up ? above : below);
    const w = root.offsetWidth;
    const box = host.el.getBoundingClientRect();
    const x = Math.max(box.left + EDGE, Math.min(align === 'end' ? a.right - w : a.left, box.left + host.el.clientWidth - w - EDGE));
    const y = up ? Math.max(view.top + EDGE, a.top - GAP - Math.min(wanted, height)) : a.bottom + GAP;
    const at = within(host.el, x, y);
    left = at.left;
    top = at.top;
    origin = `${Math.round(Math.min(w, Math.max(0, a.left + a.width / 2 - x)))}px ${up ? '100%' : '0'}`;
  }

  // 놓인 칸이 스크롤되면 팝업은 글과 함께 움직이고, 붙은 자리가 화면 밖으로 나가면 닫는다. 다른 스크롤은 자리를 따라간다
  function scrolled(e: Event): void {
    if (!host.native || e.target !== host.el) {
      if (!root?.contains(e.target as Node)) place();
      return;
    }
    const a = spot();
    const view = frame();
    if (anchor.isConnected && (a.bottom < view.top || a.top > view.bottom)) onclose();
  }

  function portal(node: HTMLElement): { destroy: () => void } {
    // 옮기면 초점이 풀리므로 안의 메뉴가 먼저 가져간 초점을 되돌린다
    const inner = document.activeElement;
    host.el.append(node);
    if (inner instanceof HTMLElement && inner !== document.activeElement && node.contains(inner)) inner.focus({ preventScroll: true });
    return { destroy: () => node.remove() };
  }

  onMount(() => {
    if (!root) return;
    const el = root;
    stack.push(el);
    const marked = mark;
    if (marked) {
      marks.set(marked, (marks.get(marked) ?? 0) + 1);
      marked.classList.add('pressed');
    }
    // 안의 입력 칸이 초점을 받았으면 자판은 남는다. 글 칸 밖에 초점이 있거나 이 팝업이 초점을 가져가면 자판은 곧 내려간다
    const now = document.activeElement;
    const stays = typing(now) && (el.contains(now) || !focus);
    dropping = stays ? 0 : keyboardHeight();
    place();
    const watch = new ResizeObserver(place);
    watch.observe(root);
    // 앞에 다른 줄이 들어와도 붙은 자리를 따라간다
    const article = anchor.closest('article');
    if (article) watch.observe(article);
    const vv = window.visualViewport;
    vv?.addEventListener('resize', place);
    if (focus && !root.contains(document.activeElement)) root.focus({ preventScroll: true });
    return () => {
      if (marked) {
        marks.set(marked, (marks.get(marked) ?? 1) - 1);
        // 이어 여는 팝업은 이 뒤에 붙으므로 그때까지 기다린다
        queueMicrotask(() => {
          if ((marks.get(marked) ?? 0) > 0) return;
          marks.delete(marked);
          marked.classList.remove('pressed');
        });
      }
      stack.splice(stack.indexOf(el), 1);
      watch.disconnect();
      vv?.removeEventListener('resize', place);
      if (focus && before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });

  /** 바깥을 누른 손가락. 스크롤이 되면 닫지 않고, 그대로 떼면 닫는다 */
  let pressed: { id: number; target: Element } | null = null;

  function press(e: PointerEvent): void {
    if (e.pointerType === 'touch') pressed = { id: e.pointerId, target: e.target as Element };
    else outside(e.target as Element);
  }

  function lift(e: PointerEvent): void {
    if (pressed?.id === e.pointerId) outside(pressed.target);
    pressed = null;
  }

  function outside(t: Element): void {
    if (!t.isConnected) return;
    // 위에 뜬 모달을 눌렀다
    if (t.closest('dialog') && !host.el.contains(t)) return;
    if (root?.contains(t) || (!loose && anchor.contains(t))) return;
    // 이 창에서 연 창을 눌렀다
    if (root && stack.slice(stack.indexOf(root)).some((p) => p.contains(t))) return;
    // 쓰던 이름은 초점이 빠질 때 정해진다
    if (root?.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
    if (loose) swallow();
    onclose();
  }

  /** 닫는 누름 뒤에 오는 click 하나를 삼킨다 */
  function swallow(): void {
    const eat = (e: MouseEvent): void => {
      e.preventDefault();
      e.stopPropagation();
      done();
    };
    const done = (): void => {
      window.removeEventListener('click', eat, true);
      clearTimeout(timer);
    };
    const timer = setTimeout(done, 500);
    window.addEventListener('click', eat, true);
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented) return;
    // 위에 모달이 떠 있으면 모달이 먼저 닫힌다
    const modal = document.querySelector('dialog[open]');
    if ((modal && modal !== host.el) || stack.at(-1) !== root) return;
    e.preventDefault();
    onclose();
  }
</script>

<!-- 안에서 보던 것이 바뀌어 초점이 빠져도 Esc 로 닫힌다 -->
<svelte:window {onkeydown} onpointerdown={press} onpointerup={lift} onpointercancel={() => (pressed = null)} onresize={place} onscrollcapture={scrolled} />

<div
  class="pop"
  role="dialog"
  tabindex="-1"
  aria-label={label}
  bind:this={root}
  use:portal
  out:leave|global
  style:left="{left}px"
  style:top="{top}px"
  style:width="{width}px"
  style:max-height="{height}px"
  style:transform-origin={origin}
>
  {@render children()}
</div>

<style>
  .pop { position: absolute; z-index: 60; max-width: calc(100vw - 24px); overflow-y: auto; overscroll-behavior: contain; outline: none; animation: pop-in var(--t-pop) var(--ease-pop); }
</style>
