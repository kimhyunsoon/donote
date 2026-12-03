<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { pushModal, type Modal } from '../lib/modal';
  import { leave, rise } from '../lib/motion';

  interface Props {
    label: string;
    /** 알림처럼 안쪽 여백이 적은 창 */
    narrow?: boolean;
    /** 뒤로 가기, 바깥 누르기, Esc, 닫기 요청으로 닫힌 뒤 한 번 */
    onclosed: () => void;
    /** 열리면 닫는 법을 알려 준다 */
    onopen: (close: () => void) => void;
    children: Snippet;
  }
  let { label, narrow = false, onclosed, onopen, children }: Props = $props();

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

  function place(): void {
    const vv = window.visualViewport;
    const top = vv?.offsetTop ?? 0;
    const bottom = vv ? vv.offsetTop + vv.height : window.innerHeight;
    const dock = document.querySelector('[data-bottom] .dock')?.getBoundingClientRect().top ?? bottom;
    const edge = Math.min(bottom, dock);
    lift = window.innerHeight - edge + GAP;
    room = Math.max(160, edge - top - GAP - TOP);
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
    return () => {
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
<button type="button" class="catch" tabindex="-1" aria-label="닫기" onclick={tap}></button>

<div
  class="pop float"
  class:narrow
  role="dialog"
  aria-label={label}
  bind:this={root}
  style:bottom="{lift}px"
  style:max-height="{room}px"
  onclickcapture={follow}
  in:rise|global
  out:leave|global
>
  {@render children()}
</div>

<style>
  .float {
    position: fixed;
    left: max(12px, env(safe-area-inset-left));
    right: max(12px, env(safe-area-inset-right));
    z-index: 60;
    max-width: 696px;
    margin: 0 auto;
    padding: 16px;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .narrow { padding: 6px; }
  .catch { position: fixed; inset: 0; z-index: 59; cursor: default; }
</style>
