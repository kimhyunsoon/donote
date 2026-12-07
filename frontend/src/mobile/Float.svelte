<script lang="ts">
  import { onMount, tick, type Snippet } from 'svelte';
  import { pushModal, type Modal } from '../lib/modal';
  import { layer, toLayer } from '../lib/layer';
  import { glide, leave, settledTop } from '../lib/motion';

  interface Props {
    label: string;
    /** 알림처럼 안쪽 여백이 적은 창 */
    narrow?: boolean;
    /** 창은 스크롤하지 않고 안의 것이 높이에 맞춰 스스로 스크롤한다 */
    fill?: boolean;
    /** 뒤로 가기, 바깥 누르기, Esc, 닫기 요청으로 닫힌 뒤 한 번 */
    onclosed: () => void;
    /** 열리면 닫는 법을 알려 준다 */
    onopen: (close: () => void) => void;
    children: Snippet;
  }
  let { label, narrow = false, fill = false, onclosed, onopen, children }: Props = $props();

  // PC 처럼 아래 막대 위에 뜬다. 화면 자판이 올라오면 자판 위에 붙는다
  const GAP = 10;
  const TOP = 16;

  let root: HTMLElement | undefined = $state();
  let lift = $state(0);
  let room = $state(0);
  let modal: Modal | undefined;
  let next: string | null = null;
  /** 닫기 요청은 한 번만 보낸다. 두 번 보내면 히스토리가 두 칸 돌아간다 */
  let closing = false;
  /** 화면에서 본 마지막 위쪽 끝. 자판이 오르내려 자리가 갑자기 바뀌면 여기서 옮겨 간다 */
  let was: number | null = null;
  /** 아래 막대의 마지막 위쪽 끝. 창과 함께 옮겨 가야 창이 막대를 덮지 않는다 */
  let dockWas: number | null = null;

  // 떠 있는 층 안의 자리로 센다. 층은 보이는 영역과 같은 자리에 있다
  function place(): void {
    const box = layer().getBoundingClientRect();
    // 막대가 옮겨 가는 중이어도 다 옮겨 간 뒤의 자리로 잰다
    const bar = document.querySelector('[data-bottom]:not(.away) .dock');
    const dock = bar ? settledTop(bar) : box.bottom;
    const edge = Math.min(box.bottom, dock);
    lift = box.bottom - edge + GAP;
    // 위 끝은 상태바 밑으로 들어가지 않는다. 상태바 높이는 CSS 에서 뺀다
    room = Math.max(160, edge - box.top - GAP - TOP);
    void tick().then(() => {
      if (!root) return;
      const now = settledTop(root);
      if (was !== null) glide(root, was - now);
      was = now;
      const bar = document.querySelector<HTMLElement>('[data-bottom]:not(.away) .dock');
      if (!bar) return;
      const at = settledTop(bar);
      if (dockWas !== null) glide(bar, dockWas - at);
      dockWas = at;
    });
  }

  onMount(() => {
    // 히스토리 한 칸을 써서 뒤로 가기와 가장자리 스와이프로 닫힌다
    modal = pushModal(() => {
      onclosed();
      const to = next;
      next = null;
      if (to !== null) location.hash = to;
    });
    place();
    onopen(close);
    const vv = window.visualViewport;
    vv?.addEventListener('resize', place);
    vv?.addEventListener('scroll', place);
    window.addEventListener('resize', place);
    // 안의 내용이 바뀌어 자란 것은 옮겨 가지 않는다
    const grown = new ResizeObserver(() => root && (was = settledTop(root)));
    if (root) grown.observe(root);
    return () => {
      grown.disconnect();
      modal?.release();
      vv?.removeEventListener('resize', place);
      vv?.removeEventListener('scroll', place);
      window.removeEventListener('resize', place);
    };
  });

  function close(): void {
    if (closing) return;
    closing = true;
    modal?.requestClose();
  }

  // 닫는 면이 화면 전체를 덮으므로, 아래 막대의 아이콘 자리를 누른 것은 그 아이콘에 넘긴다
  function tap(e: MouseEvent): void {
    const under = document.elementsFromPoint(e.clientX, e.clientY).find((el) => !el.classList.contains('catch'));
    const icon = under?.closest<HTMLElement>('[data-dock]');
    if (icon) icon.click();
    // 아래 막대의 아이콘 사이는 바깥이 아니다
    else if (!under?.closest('[data-bottom] nav')) close();
  }

  // 창이 히스토리 한 칸을 쓰므로, 안의 링크는 창이 닫힌 뒤에 옮겨 간다
  function follow(e: MouseEvent): void {
    const link = (e.target as HTMLElement).closest<HTMLAnchorElement>('a[href^="#"]');
    if (!link) return;
    e.preventDefault();
    next = link.getAttribute('href');
    close();
  }

  function onkeydown(e: KeyboardEvent): void {
    // 창 안에서 연 메뉴가 있으면 Esc 는 그 메뉴를 닫는다
    if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented || !modal?.isTop()) return;
    if ([...document.querySelectorAll('.pop')].some((p) => p !== root)) return;
    e.preventDefault();
    close();
  }
</script>

<svelte:window {onkeydown} />

<!-- 바깥을 누르면 닫힌다. 닫히며 뒤로 가는 동안 눌린 링크로 옮겨 가지 않게 화면 전체를 덮는다 -->
<button type="button" class="catch" tabindex="-1" aria-label="닫기" onclick={tap} use:toLayer></button>

<div
  class="pop float"
  class:narrow
  class:fill
  role="dialog"
  aria-label={label}
  bind:this={root}
  use:toLayer
  style:bottom="{lift}px"
  style:max-height="max(160px, calc({room}px - env(safe-area-inset-top, 0px)))"
  onclickcapture={follow}
  out:leave|global
>
  {@render children()}
</div>

<style>
  .float {
    position: absolute;
    left: max(12px, env(safe-area-inset-left));
    right: max(12px, env(safe-area-inset-right));
    z-index: 60;
    max-width: 696px;
    margin: 0 auto;
    padding: 16px;
    overflow-y: auto;
    overscroll-behavior: contain;
    /* 아래 막대에서 열리므로 아래 가운데에서 커진다 */
    transform-origin: 50% 100%;
    animation: pop-in var(--t-pop) var(--ease-pop);
  }
  .narrow { padding: 6px; }
  .fill { display: flex; flex-direction: column; overflow: hidden; }
  .catch { position: absolute; inset: 0; z-index: 59; cursor: default; }
</style>
