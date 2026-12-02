<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { pushModal, type Modal } from '../lib/modal';
  import { duration } from '../lib/motion';
  import { sheets } from './sheets.svelte';

  interface Props {
    title: string;
    /** 제목 자리에 대신 보이는 것 */
    head?: Snippet;
    /** 닫힘 애니메이션까지 끝난 뒤 한 번 */
    onclosed: () => void;
    /** 본문이 스스로 굴러간다. 시트는 본문의 높이를 화면 안으로 줄이기만 한다 */
    fill?: boolean;
    children: Snippet;
  }
  let { title, head, onclosed, fill = false, children }: Props = $props();

  let closing = $state(false);
  let dragY = $state(0);
  let from = $state(-1);
  let modal: Modal | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let next: string | null = null;

  onMount(() => {
    sheets.count += 1;
    modal = pushModal(() => {
      closing = true;
      timer = setTimeout(() => {
        timer = undefined;
        onclosed();
        if (next !== null) location.hash = next;
      }, duration('--t'));
    });
    return () => {
      sheets.count -= 1;
      modal?.release();
      // 닫히는 도중에 틀이 바뀌어도 닫힌 것으로 끝낸다
      if (timer !== undefined) {
        clearTimeout(timer);
        onclosed();
      }
    };
  });

  /** 닫기 요청은 한 번만 보낸다. 두 번 보내면 히스토리가 두 칸 돌아간다 */
  let asked = false;
  export function close(): void {
    if (asked) return;
    asked = true;
    modal?.requestClose();
  }

  // 본문 안에서 열어도 화면 전체 위에 놓는다. 옮긴 노드는 부모와 함께 지워지지 않아 직접 지운다
  function portal(node: HTMLElement): { destroy: () => void } {
    document.body.append(node);
    return { destroy: () => node.remove() };
  }

  // 시트가 히스토리 한 칸을 쓰므로, 안의 링크는 시트가 닫힌 뒤에 옮겨 간다
  function follow(e: MouseEvent): void {
    const link = (e.target as HTMLElement).closest<HTMLAnchorElement>('a[href^="#"]');
    if (!link) return;
    e.preventDefault();
    next = link.getAttribute('href');
    close();
  }

  // 머리 부분을 아래로 끌면 닫힌다. 버튼 위에서는 끌기를 시작하지 않는다
  function down(e: PointerEvent): void {
    if ((e.target as HTMLElement).closest('button')) return;
    from = e.clientY;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent): void {
    if (from >= 0) dragY = Math.max(0, e.clientY - from);
  }

  function up(): void {
    if (from < 0) return;
    from = -1;
    if (dragY > 90) close();
    else dragY = 0;
  }
</script>

<!-- 시트 안에서 연 메뉴가 있으면 Esc 는 그 메뉴를 닫는다 -->
<svelte:window onkeydown={(e) => e.key === 'Escape' && !e.isComposing && !e.defaultPrevented && !document.querySelector('.pop') && modal?.isTop() && close()} />

<div class="overlay" class:closing use:portal>
  <button class="dim" tabindex="-1" aria-label="닫기" onclick={close}></button>
  <div
    class="panel"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    class:held={from >= 0}
    style:transform={dragY > 0 && !closing ? `translateY(${dragY}px)` : undefined}
  >
    <div class="drag" role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <div class="grabber"></div>
      <div class="head">
        {#if head}{@render head()}{:else}<h2>{title}</h2>{/if}
        <button onclick={close}>닫기</button>
      </div>
    </div>
    <div class="body" class:fill onclickcapture={follow} role="presentation">{@render children()}</div>
  </div>
</div>

<style>
  /* 키보드가 올라오면 보이는 영역에 맞춰 줄어든다 */
  .overlay {
    position: fixed;
    left: 0;
    right: 0;
    top: var(--vv-top, 0px);
    height: var(--vv-height, 100dvh);
    z-index: 100;
    display: flex;
    align-items: flex-end;
    justify-content: center;
    transition: opacity var(--t) var(--ease-in);
    animation: fade var(--t) var(--ease);
  }
  .overlay.closing { opacity: 0; }
  .dim { position: fixed; inset: 0; background: var(--dim); }
  .panel {
    position: relative;
    width: 100%;
    max-height: 92%;
    display: flex;
    flex-direction: column;
    background: var(--raise);
    border-radius: 18px 18px 0 0;
    animation: slide var(--t-slow) var(--ease);
    transition: transform var(--t) var(--ease);
  }
  .panel.held { transition: none; }
  .closing .panel { transform: translateY(105%); transition: transform var(--t) var(--ease-in); }
  .drag { touch-action: none; flex-shrink: 0; }
  .grabber { width: 38px; height: 5px; border-radius: 999px; margin: 8px auto 2px; background: color-mix(in srgb, var(--sub) 45%, transparent); }
  .head { display: flex; align-items: center; justify-content: space-between; padding: 0 max(8px, env(safe-area-inset-right)) 0 max(20px, env(safe-area-inset-left)); }
  h2 { font-size: 1.07rem; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .head button { min-width: 56px; min-height: 48px; color: var(--sub); font-weight: 600; }
  .body {
    overflow-y: auto;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
  .body.fill { display: flex; flex-direction: column; min-height: 0; overflow: hidden; padding: 0; }
  @keyframes slide { from { transform: translateY(100%); } }
  @keyframes fade { from { opacity: 0; } }
</style>
