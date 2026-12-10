<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { pushModal, type Modal } from '../lib/modal';
  import { duration, easing, glide, settledTop } from '../lib/motion';
  import { sheets } from './sheets.svelte';

  interface Props {
    title: string;
    /** 손잡이 밑에 두는 줄 */
    head?: Snippet;
    /** 닫히기 시작할 때 한 번 */
    onclosing?: () => void;
    /** 닫힘 애니메이션까지 끝난 뒤 한 번 */
    onclosed: () => void;
    /** 본문이 스스로 굴러간다. 시트는 본문의 높이를 화면 안으로 줄이기만 한다 */
    fill?: boolean;
    /** 아래 여백을 좁게 둔다 */
    snug?: boolean;
    children: Snippet;
  }
  let { title, head, onclosing, onclosed, fill = false, snug = false, children }: Props = $props();

  let closing = $state(false);
  let dragY = $state(0);
  let from = $state(-1);
  let overlay: HTMLElement | undefined = $state();
  let shade: HTMLElement | undefined = $state();
  let panel: HTMLElement | undefined = $state();
  let modal: Modal | undefined;
  let next: string | null = null;
  let done = false;
  /** 화면에서 본 패널의 마지막 위쪽 끝. 자판이 오르내려 자리가 갑자기 바뀌면 여기서 옮겨 간다 */
  let was: number | null = null;
  /** 오르는 동안 본 패널의 높이 */
  let tall = 0;
  let rising: Animation | null = null;

  function finish(): void {
    if (done) return;
    done = true;
    onclosed();
    if (next !== null) location.hash = next;
  }

  // 여는 것과 닫는 것은 같은 길이로 움직이고, 여는 도중에 닫으면 그 자리에서 돌아간다
  function slide(open: boolean): Promise<unknown> {
    if (!panel || !shade) return Promise.resolve();
    const ms = duration('--t-sheet');
    const at = getComputedStyle(panel).transform;
    for (const a of [...panel.getAnimations(), ...shade.getAnimations()]) if (a.id === 'sheet') a.cancel();
    const how = { id: 'sheet', duration: ms, easing: easing('--ease-sheet'), fill: 'forwards' as const };
    // 시트는 투명도 없이 바닥에서 오르내리고, 뒤를 어둡게 하는 칸만 옅어진다
    const fade = shade.animate(open ? [{ opacity: 0 }, { opacity: 1 }] : [{ opacity: getComputedStyle(shade).opacity }, { opacity: 0 }], how);
    // 출발점은 잰 높이로 둔다. 오르는 동안 안의 내용이 늘어도 출발점이 따라 바뀌어 뒤로 튀지 않는다
    tall = panel.offsetHeight;
    const below = `translateY(${tall}px)`;
    // 닫을 때는 화면 맨 아래 밖까지 내려간다. 자판이 함께 내려가 화면이 길어져도 다 숨은 뒤에 사라진다
    const gone = `translateY(${Math.max(tall, screen.height - (settledTop(panel) - (window.visualViewport?.offsetTop ?? 0)))}px)`;
    const move = panel.animate(open ? [{ transform: below }, { transform: 'none' }] : [{ transform: at }, { transform: gone }], how);
    rising = open ? move : null;
    return Promise.all([fade.finished, move.finished]);
  }

  function moved(): void {
    if (!panel) return;
    const now = settledTop(panel);
    if (was !== null && !closing && from < 0) glide(panel, was - now);
    was = now;
  }

  /** 뒤 화면을 막았다 */
  let blocking = false;

  onMount(() => {
    // 쓰던 글 칸은 시트 뒤에서 막히므로 미리 놓는다. 그러면 자판이 시트가 오르는 동안 내려간다
    const active = document.activeElement;
    if (active instanceof HTMLElement && !overlay?.contains(active)) active.blur();
    // 다 열린 뒤에는 연 움직임을 풀어야 손잡이를 끄는 자리가 보인다
    // 뒤 화면을 막는 일은 긴 페이지에서 한 프레임을 넘겨 오르는 시트가 걸린다. 오르는 동안은 어두운 덮개가 누르기를 막으므로 다 오른 뒤에 막는다
    void slide(true).then(() => {
      if (closing) return;
      blocking = true;
      sheets.count += 1;
      for (const a of [...(panel?.getAnimations() ?? []), ...(shade?.getAnimations() ?? [])]) if (a.id === 'sheet') a.cancel();
    });
    modal = pushModal(() => {
      closing = true;
      onclosing?.();
      // 시트와 자판은 함께 내려간다. 자판이 내려가며 보이는 영역이 커져도 시트가 따라 튀지 않게 틀의 높이를 지금대로 둔다.
      // 위 끝은 보이는 영역을 계속 따른다(크롬은 자판을 내리며 옮겨 둔 보이는 영역을 되돌린다)
      if (overlay) overlay.style.height = `${overlay.getBoundingClientRect().height}px`;
      const active = document.activeElement;
      if (active instanceof HTMLElement && overlay?.contains(active)) active.blur();
      void slide(false).finally(finish);
    });
    const vv = window.visualViewport;
    vv?.addEventListener('resize', moved);
    const grown = new ResizeObserver(() => {
      if (!panel) return;
      was = settledTop(panel);
      // 오르는 동안 패널이 자라면 위 끝이 그만큼 올라간다. 남은 길에 그만큼을 더해 이어서 오른다
      const now = panel.offsetHeight;
      const grew = now - tall;
      tall = now;
      const left = rising?.playState === 'running' ? duration('--t-sheet') - Number(rising.currentTime ?? 0) : 0;
      if (grew !== 0 && left > 0) panel.animate([{ transform: `translateY(${grew}px)` }, { transform: 'none' }], { id: 'sheet', duration: left, easing: easing('--ease-sheet'), composite: 'add' });
    });
    if (panel) grown.observe(panel);
    return () => {
      if (blocking) sheets.count -= 1;
      modal?.release();
      vv?.removeEventListener('resize', moved);
      grown.disconnect();
      // 닫히는 도중에 틀이 바뀌어도 닫힌 것으로 끝낸다
      if (closing) finish();
    };
  });

  /** 닫기 요청은 한 번만 보낸다 */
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

  // 안의 링크는 시트가 다 내려간 뒤에 옮겨 간다
  function follow(e: MouseEvent): void {
    const link = (e.target as HTMLElement).closest<HTMLAnchorElement>('a[href^="#"]');
    if (!link) return;
    e.preventDefault();
    next = link.getAttribute('href');
    close();
  }

  /** 이만큼 끌거나 이보다 빠르게(px/ms) 내리면 닫힌다 */
  const FAR = 90;
  const FLICK = 0.5;
  /** 빠르기를 재는 마지막 자리와 때 */
  let last = { y: 0, at: 0, speed: 0 };

  // 머리 부분을 아래로 끌면 손가락을 따라 내려가고, 놓으면 닫히거나 돌아온다. 버튼 위에서는 끌기를 시작하지 않는다
  function down(e: PointerEvent): void {
    if ((e.target as HTMLElement).closest('button') || closing) return;
    from = e.clientY;
    last = { y: e.clientY, at: e.timeStamp, speed: 0 };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent): void {
    if (from < 0) return;
    dragY = Math.max(0, e.clientY - from);
    const dt = e.timeStamp - last.at;
    if (dt > 0) last = { y: e.clientY, at: e.timeStamp, speed: (e.clientY - last.y) / dt };
  }

  /** 놓기 전에 이만큼(ms) 멈춰 있었으면 튕긴 것으로 보지 않는다 */
  const STILL = 100;

  function up(e: PointerEvent): void {
    if (from < 0) return;
    from = -1;
    const flick = e.type === 'pointerup' && e.timeStamp - last.at < STILL && last.speed > FLICK;
    if (dragY > FAR || (dragY > 10 && flick)) close();
    else dragY = 0;
  }
</script>

<!-- 시트 안에서 연 메뉴가 있으면 Esc 는 그 메뉴를 닫는다 -->
<svelte:window onkeydown={(e) => e.key === 'Escape' && !e.isComposing && !e.defaultPrevented && !document.querySelector('.pop') && modal?.isTop() && close()} />

<div class="overlay" class:closing use:portal bind:this={overlay}>
  <button class="dim" tabindex="-1" aria-label="닫기" onclick={close} bind:this={shade}></button>
  <div
    class="panel"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    class:held={from >= 0}
    bind:this={panel}
    style:transform={dragY > 0 ? `translateY(${dragY}px)` : undefined}
  >
    <div class="drag" role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
      <div class="grabber"></div>
      <!-- 닫기는 손잡이를 끌어 내리거나 뒤를 누른다. 제목은 읽는 이에게만 알린다 -->
      {#if head}<div class="head">{@render head()}</div>{/if}
    </div>
    <div class="body" class:fill class:snug onclickcapture={follow} role="presentation">{@render children()}</div>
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
  }
  .overlay.closing { pointer-events: none; }
  /* 화면 자판 둘레로 비치는 뒤도 어둡게 하도록 보이는 영역이 아니라 화면 전체를 덮는다 */
  .dim { position: fixed; left: 0; right: 0; top: 0; height: 100lvh; background: var(--dim); }
  /* 태블릿처럼 넓은 화면에서는 아래 막대와 같은 너비로 가운데에 둔다 */
  .panel {
    position: relative;
    width: 100%;
    max-width: 720px;
    max-height: 80%;
    display: flex;
    flex-direction: column;
    background: var(--raise);
    border-radius: 18px 18px 0 0;
    transition: transform var(--t-sheet) var(--ease-sheet);
  }
  .panel.held { transition: none; }
  /* 화면 자판 둘레로 시트 아래가 비치지 않게 시트 바탕을 화면 아래까지 잇는다 */
  .panel::after { content: ''; position: absolute; left: 0; right: 0; top: 100%; height: 100lvh; background: var(--raise); pointer-events: none; }
  .drag { touch-action: none; flex-shrink: 0; }
  /* 손잡이만 있어도 손가락으로 잡을 만한 높이를 둔다 */
  .grabber { width: 38px; height: 5px; border-radius: 999px; margin: 10px auto 11px; background: color-mix(in srgb, var(--sub) 45%, transparent); }
  /* 왼쪽에 두어 오른쪽에 끌 자리를 남긴다 */
  .head { display: flex; align-items: center; padding: 0 max(16px, env(safe-area-inset-right)) 8px max(16px, env(safe-area-inset-left)); }
  .body {
    overflow-y: auto;
    padding: 4px max(16px, env(safe-area-inset-right)) max(16px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }
  .body.snug { padding-bottom: max(12px, env(safe-area-inset-bottom)); }
  /* 화면 자판 위에서는 아래 안전 영역이 없다 */
  :global(html.kb) .body.snug { padding-bottom: 12px; }
  .body.fill { display: flex; flex-direction: column; min-height: 0; overflow: hidden; padding: 0; }
</style>
