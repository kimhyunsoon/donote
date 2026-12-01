<script lang="ts">
  import { onMount, type Snippet } from 'svelte';

  interface Props {
    label: string;
    /** 이 칸의 아래에 붙는다. 자리가 모자라면 위에 붙는다 */
    anchor: HTMLElement;
    width?: number;
    /** 글을 쓰는 중에 뜨면 초점을 가져가지 않는다 */
    focus?: boolean;
    onclose: () => void;
    children: Snippet;
  }
  let { label, anchor, width = 300, focus = true, onclose, children }: Props = $props();

  const GAP = 6;
  const EDGE = 12;

  // 안의 메뉴가 초점을 가져가기 전에 본다
  const before = document.activeElement;

  let root: HTMLElement | undefined = $state();
  let left = $state(0);
  let top = $state(0);
  let height = $state(0);

  function place(): void {
    if (!root) return;
    const a = anchor.getBoundingClientRect();
    const w = root.offsetWidth;
    const below = window.innerHeight - a.bottom - GAP - EDGE;
    const above = a.top - GAP - EDGE;
    const wanted = root.scrollHeight + 2;
    const up = wanted > below && above > below;
    height = Math.max(120, up ? above : below);
    left = Math.max(EDGE, Math.min(a.left, window.innerWidth - w - EDGE));
    top = up ? Math.max(EDGE, a.top - GAP - Math.min(wanted, height)) : a.bottom + GAP;
  }

  onMount(() => {
    if (!root) return;
    place();
    const watch = new ResizeObserver(place);
    watch.observe(root);
    // 앞에 다른 줄이 들어와도 붙은 자리를 따라간다
    const host = anchor.closest('article');
    if (host) watch.observe(host);
    if (focus && !root.contains(document.activeElement)) root.focus({ preventScroll: true });
    return () => {
      watch.disconnect();
      if (focus && before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });

  function outside(e: PointerEvent): void {
    const t = e.target as Element;
    if (t.closest('dialog')) return;
    if (!root?.contains(t) && !anchor.contains(t)) onclose();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented) return;
    // 위에 모달이 떠 있으면 모달이 먼저 닫힌다
    if (document.querySelector('dialog[open]')) return;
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
  style:left="{left}px"
  style:top="{top}px"
  style:width="{width}px"
  style:max-height="{height}px"
>
  {@render children()}
</div>

<style>
  .pop { position: fixed; z-index: 60; max-width: calc(100vw - 24px); overflow-y: auto; outline: none; animation: in 0.12s ease-out; }
  @keyframes in { from { opacity: 0; transform: translateY(4px); } }
</style>
