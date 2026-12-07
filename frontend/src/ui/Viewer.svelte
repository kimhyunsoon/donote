<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { fileUrl, prepare, saveClick, saveUrl } from '../lib/files';
  import { duration, easing } from '../lib/motion';
  import { pushModal, type Modal } from '../lib/modal';
  import { viewer, type Photo } from '../stores/viewer.svelte';
  import { viewport } from '../stores/viewport.svelte';

  const MAX = 8;
  const DOUBLE = 2.5;
  const KEY_ZOOM = 1.25;
  const PAN = 60;
  /** 이만큼 밀면 넘어간다 */
  const SWIPE = 70;
  /** 가장자리에서 시작한 스와이프는 뒤로 가기다 */
  const EDGE = 28;
  const TAP = 300;

  // 아래에서 보던 자리
  const before = document.activeElement;

  let dialog: HTMLDialogElement | undefined = $state();
  let stage: HTMLElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);
  let modal: Modal | undefined;
  let closing = false;

  let scale = $state(1);
  let x = $state(0);
  let y = $state(0);
  /** 옆으로 미는 중인 만큼 */
  let slide = $state(0);
  let held = $state(false);
  let note = $state('');
  let failed = $state.raw<ReadonlySet<string>>(new Set());
  /** 열어 보고 알게 된 크기 */
  let sizes = $state.raw<ReadonlyMap<string, { w: number; h: number }>>(new Map());

  const photos = $derived(viewer.photos);
  const index = $derived(photos.findIndex((p) => p.key === viewer.key));
  const photo = $derived(photos[index]);

  $effect(() => {
    if (photo) prepare(photo.file, photo.meta.name);
  });
  const near = $derived(photos.flatMap((p, i) => (Math.abs(i - index) <= 1 ? [{ p, i }] : [])));
  const prev = $derived(photos[index - 1]);
  const next = $derived(photos[index + 1]);

  onMount(() => {
    dialog?.showModal();
    stage?.focus();
    void grow();
    modal = pushModal(() => {
      shrink();
      viewer.close();
    });
    const stop = (e: Event): void => e.preventDefault();
    // 사파리는 두 손가락 확대를 따로 알린다
    dialog?.addEventListener('gesturestart', stop, { passive: false });
    stage?.addEventListener('wheel', wheel, { passive: false });
    return () => {
      modal?.release();
      viewer.close();
      clearTimeout(timer);
      if (before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
    };
  });

  /** 보고 있는 사진 */
  function current(): HTMLImageElement | null {
    return stage?.querySelector<HTMLImageElement>('.slide[aria-hidden="false"] img') ?? null;
  }

  /** 문서에 보이는 그 사진의 썸네일 */
  function thumbOf(key: string): HTMLImageElement | null {
    const [place = '', file, n] = key.split(':');
    const [block, ...cell] = place.split(' ');
    let host = document.querySelector<HTMLElement>(`main [data-block="${CSS.escape(block ?? '')}"]`);
    if (host && cell.length > 0) host = host.querySelector<HTMLElement>(`[data-cell="${CSS.escape(cell.join(' '))}"]`);
    const same = [...(host?.querySelectorAll<HTMLElement>('[data-file]') ?? [])].filter((x) => x.dataset.file === file);
    const img = same[Number(n)]?.querySelector('img') ?? null;
    if (!img) return null;
    const r = img.getBoundingClientRect();
    return r.width > 0 && r.bottom > 0 && r.top < innerHeight ? img : null;
  }

  /** 누른 썸네일 자리에서 커진다 */
  async function grow(): Promise<void> {
    const ms = duration('--t-slow');
    const key = viewer.key;
    const thumb = key ? thumbOf(key) : null;
    if (ms === 0 || !thumb) return;
    const from = thumb.getBoundingClientRect();
    await tick();
    // 사진의 크기는 무대의 크기를 잰 뒤에 정해진다
    for (let i = 0; i < 3 && !(current()?.getBoundingClientRect().width ?? 0); i++) await new Promise(requestAnimationFrame);
    const img = current();
    const to = img?.getBoundingClientRect();
    if (!img || !to || to.width === 0) return;
    const dx = from.left + from.width / 2 - (to.left + to.width / 2);
    const dy = from.top + from.height / 2 - (to.top + to.height / 2);
    img.animate([{ transform: `translate(${dx}px, ${dy}px) scale(${from.width / to.width})` }, { transform: 'none' }], { duration: ms, easing: easing('--ease') });
  }

  /**
   * 닫힐 때 보던 사진이 그 썸네일 자리로 돌아간다. 썸네일이 보이지 않으면 그 자리에서 옅어진다.
   * 창은 바로 닫히고 복사본만 움직인다
   */
  function shrink(): void {
    const ms = duration('--t-slow');
    const img = current();
    if (ms === 0 || !img || !photo) return;
    const at = img.getBoundingClientRect();
    const thumb = thumbOf(photo.key);
    const to = thumb?.getBoundingClientRect();
    const shade = document.body.appendChild(document.createElement('div'));
    shade.className = 'flying shade';
    const copy = document.body.appendChild(img.cloneNode() as HTMLImageElement);
    copy.removeAttribute('style');
    copy.alt = '';
    copy.className = 'flying';
    for (const [k, v] of [['left', at.left], ['top', at.top], ['width', at.width], ['height', at.height]] as const) copy.style.setProperty(k, `${v}px`);
    const out = { duration: thumb ? ms : duration('--t'), easing: easing(thumb ? '--ease' : '--ease-in'), fill: 'forwards' as const };
    shade.animate([{ opacity: 1 }, { opacity: 0 }], out);
    const end = to
      ? { transform: `translate(${to.left - at.left}px, ${to.top - at.top}px) scale(${to.width / at.width}, ${to.height / at.height})` }
      : { opacity: 0 };
    void copy
      .animate([{ transform: 'none', opacity: 1 }, end], out)
      .finished.catch(() => undefined)
      .finally(() => {
        copy.remove();
        shade.remove();
      });
  }

  function close(): void {
    if (closing) return;
    closing = true;
    modal?.requestClose();
  }

  // 보는 동안 다른 곳에서 지운 사진은 그 자리의 다음 사진으로 넘어간다
  let last = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const i = index;
    const count = photos.length;
    untrack(() => {
      if (i >= 0) {
        last = i;
        return;
      }
      if (viewer.key === null) return;
      const to = photos[Math.min(last, count - 1)];
      if (!to) return close();
      show(to);
      note = '보던 사진이 지워졌어요.';
      clearTimeout(timer);
      timer = setTimeout(() => (note = ''), 3000);
    });
  });

  function show(p: Photo | undefined): void {
    slide = 0;
    if (!p) return;
    reset();
    viewer.key = p.key;
  }

  function reset(): void {
    scale = 1;
    x = 0;
    y = 0;
  }

  function sizeOf(p: Photo): { w: number; h: number } {
    const known = sizes.get(p.key);
    const w = known?.w ?? p.meta.width ?? width;
    const h = known?.h ?? p.meta.height ?? height;
    const fit = Math.min(width / w, height / h, 1);
    return { w: w * fit, h: h * fit };
  }

  function bound(): void {
    if (!photo) return;
    const s = sizeOf(photo);
    const mx = Math.max(0, (s.w * scale - width) / 2);
    const my = Math.max(0, (s.h * scale - height) / 2);
    x = Math.min(mx, Math.max(-mx, x));
    y = Math.min(my, Math.max(-my, y));
  }

  // 창의 크기가 바뀌어도 사진이 밖으로 나가지 않는다
  $effect(() => {
    void width;
    void height;
    untrack(bound);
  });

  /** 화면의 이 자리를 그대로 둔 채 확대한다 */
  function zoom(to: number, px = 0, py = 0): void {
    const s = Math.min(MAX, Math.max(1, to));
    x = px - (px - x) * (s / scale);
    y = py - (py - y) * (s / scale);
    scale = s;
    bound();
  }

  /** 가운데에서 잰 자리 */
  function spot(cx: number, cy: number): [number, number] {
    const r = stage?.getBoundingClientRect();
    return r ? [cx - r.left - r.width / 2, cy - r.top - r.height / 2] : [0, 0];
  }

  function wheel(e: WheelEvent): void {
    e.preventDefault();
    const by = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
    zoom(scale * Math.exp(Math.max(-120, Math.min(120, by)) * -0.0025), ...spot(e.clientX, e.clientY));
  }

  // 누르기, 밀기, 두 손가락

  const points = new Map<number, { x: number; y: number }>();
  let from = { x: 0, y: 0, at: 0 };
  let moved = false;
  let pinched = false;
  let edge = false;
  let tap = { x: 0, y: 0, at: 0 };

  const two = (): { gap: number; cx: number; cy: number } => {
    const [a, b] = [...points.values()] as [{ x: number; y: number }, { x: number; y: number }];
    return { gap: Math.hypot(a.x - b.x, a.y - b.y), cx: (a.x + b.x) / 2, cy: (a.y + b.y) / 2 };
  };

  function down(e: PointerEvent): void {
    if (e.button !== 0 || points.size >= 2) return;
    stage?.setPointerCapture(e.pointerId);
    points.set(e.pointerId, { x: e.clientX, y: e.clientY });
    held = true;
    if (points.size === 1) {
      from = { x: e.clientX, y: e.clientY, at: e.timeStamp };
      moved = false;
      pinched = false;
      edge = e.pointerType === 'touch' && e.clientX <= EDGE;
    } else {
      pinched = true;
      slide = 0;
    }
  }

  function move(e: PointerEvent): void {
    const was = points.get(e.pointerId);
    if (!was) return;
    if (points.size === 2) {
      const a = two();
      points.set(e.pointerId, { x: e.clientX, y: e.clientY });
      const b = two();
      x += b.cx - a.cx;
      y += b.cy - a.cy;
      if (a.gap > 0) zoom(scale * (b.gap / a.gap), ...spot(b.cx, b.cy));
      return;
    }
    points.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (Math.hypot(e.clientX - from.x, e.clientY - from.y) > 6) moved = true;
    if (!moved || pinched) return;
    if (scale > 1) {
      x += e.clientX - was.x;
      y += e.clientY - was.y;
      bound();
    } else if (!edge) {
      const by = e.clientX - from.x;
      // 끝에서는 덜 밀린다
      slide = (by > 0 ? prev : next) ? by : by * 0.25;
    }
  }

  function up(e: PointerEvent): void {
    if (!points.delete(e.pointerId) || points.size > 0) return;
    held = false;
    const by = e.clientX - from.x;
    if (e.type === 'pointercancel' || pinched) slide = 0;
    else if (moved && scale === 1 && !edge) {
      const fast = Math.abs(by) > 24 && Math.abs(by) / Math.max(1, e.timeStamp - from.at) > 0.5;
      if (Math.abs(by) > SWIPE || fast) show(by > 0 ? prev : next);
      else slide = 0;
    } else if (!moved) {
      const again = e.timeStamp - tap.at < TAP && Math.hypot(e.clientX - tap.x, e.clientY - tap.y) < 30;
      tap = again ? { x: 0, y: 0, at: 0 } : { x: e.clientX, y: e.clientY, at: e.timeStamp };
      if (again && scale > 1) reset();
      else if (again) zoom(DOUBLE, ...spot(e.clientX, e.clientY));
    }
  }

  function key(e: KeyboardEvent): void {
    // 아래 화면의 단축키가 움직이지 않게 한다
    e.stopPropagation();
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    const pan = e.shiftKey && scale > 1;
    if (e.key === 'ArrowLeft') pan ? (x += PAN) : show(prev);
    else if (e.key === 'ArrowRight') pan ? (x -= PAN) : show(next);
    else if (e.key === 'ArrowUp') y += PAN;
    else if (e.key === 'ArrowDown') y -= PAN;
    else if (e.key === 'Home') show(photos[0]);
    else if (e.key === 'End') show(photos.at(-1));
    else if (e.key === '+' || e.key === '=') zoom(scale * KEY_ZOOM);
    else if (e.key === '-') zoom(scale / KEY_ZOOM);
    else if (e.key === '0') reset();
    else return;
    e.preventDefault();
    bound();
  }

  function loaded(p: Photo, e: Event): void {
    const img = e.currentTarget as HTMLImageElement;
    sizes = new Map([...sizes, [p.key, { w: img.naturalWidth, h: img.naturalHeight }]]);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  aria-label="사진 보기"
  onkeydown={key}
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onclose={close}
>
  {#if photo}
    <header>
      <span class="name">{photo.meta.name}</span>
      <span class="num dim">{index + 1} / {photos.length}</span>
      <span class="grow"></span>
      {#if scale > 1}<span class="num dim">확대 {Math.round(scale * 100)}%</span>{/if}
      <a href={saveUrl(photo.file)} download={photo.meta.name} draggable="false" onclick={(e) => photo && saveClick(e, photo.file, photo.meta.name)}>받기</a>
      <button type="button" onclick={close}>닫기</button>
    </header>
    <div class="mid">
      {#if viewport.desktop && photos.length > 1}
        <button type="button" class="side" disabled={!prev} aria-label="앞 사진" onclick={() => show(prev)}>{#if prev}<img src={fileUrl(prev.file)} alt="" draggable="false" />{/if}</button>
      {/if}
      <!-- 사진을 누르고 미는 자리. 키보드는 화살표와 + - 0 이 맡는다 -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions -->
      <div class="stage" class:held tabindex="0" role="group" aria-label={photo.meta.name} bind:this={stage} bind:clientWidth={width} bind:clientHeight={height} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
        {#each near as { p, i } (p.key)}
          {@const s = sizeOf(p)}
          {@const on = i === index}
          <div class="slide" aria-hidden={!on} style:transform="translateX(calc({(i - index) * 100}% + {(i - index) * 24 + slide}px))">
            {#if failed.has(p.file)}
              <span class="fail">열 수 없는 사진이에요.</span>
            {:else}
              <img
                src={fileUrl(p.file)}
                alt={p.meta.name}
                draggable="false"
                style:width="{s.w}px"
                style:height="{s.h}px"
                style:transform={on ? `translate(${x}px, ${y}px) scale(${scale})` : undefined}
                onload={(e) => loaded(p, e)}
                onerror={() => (failed = new Set([...failed, p.file]))}
              />
            {/if}
          </div>
        {/each}
      </div>
      {#if viewport.desktop && photos.length > 1}
        <button type="button" class="side" disabled={!next} aria-label="다음 사진" onclick={() => show(next)}>{#if next}<img src={fileUrl(next.file)} alt="" draggable="false" />{/if}</button>
      {/if}
    </div>
  {/if}
  <p class="note" role="status">{note}</p>
</dialog>

<style>
  dialog {
    position: fixed;
    inset: 0;
    width: 100%;
    max-width: none;
    height: 100%;
    max-height: none;
    margin: 0;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left);
    border: 0;
    background: var(--view);
    color: var(--viewink);
    overflow: hidden;
    overscroll-behavior: contain;
    animation: in var(--t-fast) var(--ease);
  }
  dialog[open] { display: flex; flex-direction: column; }
  dialog::backdrop { background: var(--view); }
  header { display: flex; align-items: center; gap: 12px; min-height: 64px; padding: 8px 16px 8px 24px; flex-shrink: 0; }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dim { opacity: 0.75; white-space: nowrap; }
  header a, header button { display: inline-flex; align-items: center; min-height: 44px; padding: 0 12px; border-radius: var(--r); white-space: nowrap; flex-shrink: 0; transition: background-color var(--t-fast) var(--ease); }
  .mid { flex: 1; min-height: 0; display: flex; align-items: center; gap: 12px; padding: 0 16px 16px; }
  .stage { position: relative; flex: 1; min-width: 0; align-self: stretch; overflow: hidden; outline: none; touch-action: none; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; cursor: grab; }
  .stage.held { cursor: grabbing; }
  .slide { position: absolute; inset: 0; display: grid; place-items: center; }
  .stage:not(.held) .slide, .stage:not(.held) .slide img { transition: transform var(--t) var(--ease); }
  .slide img { max-width: none; }
  .side { width: 70px; height: 130px; border-radius: var(--r); overflow: hidden; opacity: 0.4; flex-shrink: 0; transition: opacity var(--t-fast) var(--ease); }
  .side:disabled { visibility: hidden; }
  .side img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .fail { opacity: 0.75; }
  .note { position: absolute; left: 0; right: 0; bottom: 40px; text-align: center; pointer-events: none; }
  :focus-visible { outline-color: var(--viewink); }
  @media (hover: hover) {
    header a:hover, header button:hover { background: var(--viewsel); }
    .side:hover { opacity: 0.8; }
  }
  @media (max-width: 1023.98px) {
    header { gap: 8px; padding: 6px 8px 6px 16px; }
    .mid { padding: 0; }
  }
  @keyframes in { from { opacity: 0; } }
</style>
