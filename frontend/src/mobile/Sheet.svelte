<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { pushModal, type Modal } from '../lib/modal';

  interface Props {
    title: string;
    /** 닫힘 애니메이션까지 끝난 뒤 한 번 */
    onclosed: () => void;
    children: Snippet;
  }
  let { title, onclosed, children }: Props = $props();

  let closing = $state(false);
  let dragY = $state(0);
  let from = -1;
  let modal: Modal | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;

  onMount(() => {
    modal = pushModal(() => {
      closing = true;
      timer = setTimeout(() => {
        timer = undefined;
        onclosed();
      }, 190);
    });
    return () => {
      modal?.release();
      // 닫히는 도중에 틀이 바뀌어도 닫힌 것으로 끝낸다
      if (timer !== undefined) {
        clearTimeout(timer);
        onclosed();
      }
    };
  });

  export function close(): void {
    modal?.requestClose();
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

<svelte:window onkeydown={(e) => e.key === 'Escape' && !e.isComposing && close()} />

<div class="overlay" class:closing>
  <button class="dim" tabindex="-1" aria-label="닫기" onclick={close}></button>
  <div
    class="panel"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    style:transform={dragY > 0 && !closing ? `translateY(${dragY}px)` : undefined}
  >
    <div class="drag" role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <div class="grabber"></div>
      <div class="head">
        <h2>{title}</h2>
        <button onclick={close}>닫기</button>
      </div>
    </div>
    <div class="body">{@render children()}</div>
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
    transition: opacity 0.18s;
    animation: fade 0.18s;
  }
  .overlay.closing { opacity: 0; }
  .dim { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.4); }
  .panel {
    position: relative;
    width: 100%;
    max-height: 92%;
    display: flex;
    flex-direction: column;
    background: var(--bg);
    border-radius: 18px 18px 0 0;
    animation: slide 0.22s cubic-bezier(0.2, 0.9, 0.3, 1);
  }
  .closing .panel { transform: translateY(105%); transition: transform 0.18s ease-in; }
  .drag { touch-action: none; flex-shrink: 0; }
  .grabber { width: 38px; height: 5px; border-radius: 999px; margin: 8px auto 2px; background: color-mix(in srgb, var(--text-sub) 45%, transparent); }
  .head { display: flex; align-items: center; justify-content: space-between; padding: 0 max(8px, env(safe-area-inset-right)) 0 max(20px, env(safe-area-inset-left)); }
  h2 { font-size: 1.07rem; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .head button { min-width: 56px; min-height: 48px; color: var(--text-sub); font-weight: 600; }
  .body {
    overflow-y: auto;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
  @keyframes slide { from { transform: translateY(45%); opacity: 0.6; } }
  @keyframes fade { from { opacity: 0; } }
</style>
