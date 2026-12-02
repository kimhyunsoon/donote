<script module lang="ts">
  /** 열린 순서. 겹쳐 열리면 나중 것부터 닫힌다 */
  const stack: HTMLElement[] = [];
</script>

<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { leave } from '../lib/motion';

  interface Props {
    label: string;
    /** 이 칸의 아래에 붙는다. 자리가 모자라면 위에 붙는다 */
    anchor: HTMLElement;
    width?: number;
    /** end 면 오른쪽 끝을 붙은 칸의 오른쪽 끝에 맞춘다 */
    align?: 'start' | 'end';
    /** 글을 쓰는 중에 뜨면 초점을 가져가지 않는다 */
    focus?: boolean;
    onclose: () => void;
    children: Snippet;
  }
  let { label, anchor, width = 300, align = 'start', focus = true, onclose, children }: Props = $props();

  const GAP = 6;
  const EDGE = 12;

  // 안의 메뉴가 초점을 가져가기 전에 본다
  const before = document.activeElement;

  let root: HTMLElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);
  let height = $state(0);

  function place(): void {
    // 붙은 자리가 옮겨 가는 동안에는 있던 곳에 둔다
    if (!root || !anchor.isConnected) return;
    const a = anchor.getBoundingClientRect();
    const w = root.offsetWidth;
    // 화면 자판과 아래 막대에 가리지 않게 보이는 영역 안에 둔다
    const vv = window.visualViewport;
    const view = { top: vv?.offsetTop ?? 0, bottom: vv ? vv.offsetTop + vv.height : window.innerHeight };
    const bars = [...document.querySelectorAll('[data-bottom]')].map((b) => b.getBoundingClientRect().top);
    const below = Math.min(view.bottom, ...bars) - a.bottom - GAP - EDGE;
    const above = a.top - view.top - GAP - EDGE;
    const wanted = root.scrollHeight + 2;
    const up = wanted > below && above > below;
    height = Math.max(120, up ? above : below);
    left = Math.max(EDGE, Math.min(align === 'end' ? a.right - w : a.left, window.innerWidth - w - EDGE));
    top = up ? Math.max(view.top + EDGE, a.top - GAP - Math.min(wanted, height)) : a.bottom + GAP;
  }

  onMount(() => {
    if (!root) return;
    const el = root;
    stack.push(el);
    place();
    const watch = new ResizeObserver(place);
    watch.observe(root);
    // 앞에 다른 줄이 들어와도 붙은 자리를 따라간다
    const host = anchor.closest('article');
    if (host) watch.observe(host);
    const vv = window.visualViewport;
    vv?.addEventListener('resize', place);
    vv?.addEventListener('scroll', place);
    if (focus && !root.contains(document.activeElement)) root.focus({ preventScroll: true });
    return () => {
      stack.splice(stack.indexOf(el), 1);
      watch.disconnect();
      vv?.removeEventListener('resize', place);
      vv?.removeEventListener('scroll', place);
      if (focus && before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });

  function outside(e: PointerEvent): void {
    const t = e.target as Element;
    if (t.closest('dialog')) return;
    if (root?.contains(t) || anchor.contains(t)) return;
    // 이 창에서 연 창을 눌렀다
    if (root && stack.slice(stack.indexOf(root)).some((p) => p.contains(t))) return;
    // 쓰던 이름은 초점이 빠질 때 정해진다
    if (root?.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
    onclose();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented) return;
    // 위에 모달이 떠 있으면 모달이 먼저 닫힌다
    if (document.querySelector('dialog[open]') || stack.at(-1) !== root) return;
    e.preventDefault();
    onclose();
  }
</script>

<!-- 안에서 보던 것이 바뀌어 초점이 빠져도 Esc 로 닫힌다 -->
<svelte:window {onkeydown} onpointerdown={outside} onresize={place} onscrollcapture={place} />

<div
  class="pop"
  role="dialog"
  tabindex="-1"
  aria-label={label}
  bind:this={root}
  out:leave|global
  style:left="{left}px"
  style:top="{top}px"
  style:width="{width}px"
  style:max-height="{height}px"
>
  {@render children()}
</div>

<style>
  .pop { position: fixed; z-index: 60; max-width: calc(100vw - 24px); overflow-y: auto; outline: none; animation: in var(--t) var(--ease); }
  @keyframes in { from { opacity: 0; transform: translateY(4px); } }
</style>
