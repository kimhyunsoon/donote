<script lang="ts">
  import { tick } from 'svelte';
  import { fileUrl, isImage, MIN_THUMB, opensInline, prepare, saveClick, saveUrl } from '../lib/files';
  import { fade } from '../lib/motion';
  import { own, type FileBlock, type Page } from '../lib/page';
  import FileChip from '../parts/FileChip.svelte';
  import Thumb from '../parts/Thumb.svelte';
  import { viewer } from '../stores/viewer.svelte';
  import Segmented from '../ui/Segmented.svelte';

  interface Props {
    page: Page;
    block: FileBlock;
    onshow: (as: FileBlock['as']) => void;
    onresize: (w: number) => void;
    /** 모바일에서 크기 손잡이를 보인다. 사진 밖을 누르거나 스크롤하면 끝난다 */
    sizing?: boolean;
    onsized?: () => void;
  }
  let { page, block, onshow, onresize, sizing = false, onsized = () => {} }: Props = $props();

  /** 이보다 좁으면 막대를 곁에 둔다 */
  const SMALL = 340;

  let failed = $state<string | null>(null);
  let img: HTMLImageElement | undefined = $state();
  let frame: HTMLElement | undefined = $state();
  /** 끄는 동안의 너비 */
  let pulled = $state<number | null>(null);
  let width = $state(0);

  const file = $derived(own(page.files, block.file));
  const image = $derived(file !== undefined && isImage(file));
  const thumb = $derived(image && block.as === 'thumb' && failed !== block.file);

  let box: HTMLElement | undefined = $state();

  $effect(() => {
    if (!sizing) return;
    const out = (e: Event): void => {
      if (pulled === null && !box?.contains(e.target as Node)) onsized();
    };
    // 크기를 고치는 동안 사진을 눌러도 뷰어를 열지 않는다
    const tap = (e: MouseEvent): void => {
      if (!box?.contains(e.target as Node) || (e.target as Element).closest('.pull')) return;
      e.preventDefault();
      e.stopPropagation();
      onsized();
    };
    window.addEventListener('pointerdown', out, true);
    window.addEventListener('scroll', out, true);
    window.addEventListener('click', tap, true);
    return () => {
      window.removeEventListener('pointerdown', out, true);
      window.removeEventListener('scroll', out, true);
      window.removeEventListener('click', tap, true);
    };
  });

  function stand(): void {
    frame?.closest<HTMLElement>('[data-block]')?.focus({ preventScroll: true });
  }

  // 모양이 바뀌면 막대가 옮겨 가므로 누르던 것을 다시 잡는다
  async function show(as: FileBlock['as']): Promise<void> {
    const inside = frame?.contains(document.activeElement);
    onshow(as);
    await tick();
    if (!inside) return;
    // 블럭에 서야 막대가 보이고, 보여야 초점을 둘 수 있다
    stand();
    frame?.querySelector<HTMLElement>('[role=radio][aria-checked=true]')?.focus({ preventScroll: true });
  }

  function key(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing) return;
    e.preventDefault();
    e.stopPropagation();
    stand();
  }

  function pull(e: PointerEvent): void {
    if (e.button !== 0 || !img || !frame) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    const from = { x: e.clientX, w: img.getBoundingClientRect().width };
    const most = frame.getBoundingClientRect().width;
    let moved = false;
    const move = (m: PointerEvent): void => {
      if (!moved && Math.abs(m.clientX - from.x) < 2) return;
      moved = true;
      pulled = Math.round(Math.min(most, Math.max(MIN_THUMB, from.w + m.clientX - from.x)));
    };
    const stop = (): void => {
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', up);
      handle.removeEventListener('pointercancel', stop);
      window.removeEventListener('keydown', key, true);
      pulled = null;
    };
    const up = (): void => {
      const w = pulled;
      stop();
      if (w !== null) onresize(w);
    };
    const key = (k: KeyboardEvent): void => {
      if (k.key !== 'Escape') return;
      k.preventDefault();
      k.stopPropagation();
      stop();
    };
    handle.setPointerCapture(e.pointerId);
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', up);
    handle.addEventListener('pointercancel', stop);
    window.addEventListener('keydown', key, true);
  }
</script>

{#snippet bar()}
  {#if file}
    <div class="bar" contenteditable="false">
      {#if image}
        <Segmented label="모양" options={[{ value: 'thumb', label: '썸네일' }, { value: 'file', label: '파일' }]} value={block.as} onchange={(as) => void show(as)} />
        <button type="button" class="act" onclick={() => viewer.open(`${block.id}:${block.file}:0`)}>보기</button>
      {:else if opensInline(file)}
        <a class="act" href={fileUrl(block.file)} target="_blank" rel="noopener noreferrer" draggable="false">열기</a>
      {/if}
      <a class="act" href={saveUrl(block.file)} download={file.name} draggable="false" onpointerdown={() => prepare(block.file, file.name)} onclick={(e) => saveClick(e, block.file)}>받기</a>
    </div>
  {/if}
{/snippet}

<!-- 올리던 블럭이 파일이 되면 옅게 나타난다 -->
<div class="holder" role="presentation" bind:this={frame} onkeydown={key} in:fade>
  {#if thumb && file}
    <div class="thumb" class:pulling={pulled !== null} class:sizing class:small={width < SMALL} bind:clientWidth={width} bind:this={box}>
      <Thumb bind:img id={block.file} {file} width={pulled ?? block.w} tabindex={-1} onfail={() => (failed = block.file)} />
      <button type="button" class="pull" tabindex="-1" aria-label="크기 조절" onpointerdown={pull}></button>
      <div class="over">{@render bar()}</div>
    </div>
  {:else}
    <div class="row"><FileChip id={block.file} {file} block alone />{@render bar()}</div>
  {/if}
</div>

<style>
  .holder { padding: 5px 0; }
  .thumb { position: relative; width: fit-content; max-width: 100%; border-radius: 2px; outline: 1px solid transparent; outline-offset: 2px; }
  :global(.blk:focus-within) .thumb, .pulling { outline-color: var(--edgeon); }
  .thumb :global(a.thumb:focus-visible) { outline: none; }
  .pull { position: absolute; right: -9px; top: 0; bottom: 0; width: 18px; cursor: ew-resize; touch-action: none; }
  .pull::after { content: ''; position: absolute; right: 1px; top: 50%; width: 8px; height: min(30px, 60%); transform: translateY(-50%); border-radius: 8px; background: var(--acc); box-shadow: 0 0 0 2px var(--bg); }
  .over { position: absolute; left: 8px; top: 8px; z-index: 2; }
  .small .over { left: calc(100% + 18px); top: 0; }
  .row { display: flex; align-items: center; gap: 10px; }
  .bar { display: flex; align-items: center; gap: 2px; padding: 4px; border: 1px solid var(--line); border-radius: var(--r); background: var(--raise); font-size: var(--fs-menu); flex-shrink: 0; }
  .over .bar { box-shadow: var(--shadow); }
  .bar :global(.seg) { border: 0; padding: 0; }
  .act { display: inline-flex; align-items: center; min-height: 32px; padding: 0 12px; border-radius: calc(var(--r) - 2px); color: var(--sub); white-space: nowrap; }
  .act:hover { background: var(--sel); color: var(--ink); }
  .bar, .pull { visibility: hidden; }
  :global(.blk:hover) .bar, :global(.blk:focus-within) .bar, :global(.blk:hover) .pull, :global(.blk:focus-within) .pull { visibility: visible; }
  .pulling .bar { visibility: hidden; }
  /* 모바일은 떠 있는 막대 대신 꾹 누르기 메뉴를 쓰고, 크기 손잡이는 메뉴에서 고른 동안 사진 안쪽에 둔다 */
  @media (max-width: 1023.98px) {
    .bar, .over { display: none; }
    :global(.blk:focus-within) .thumb { outline-color: transparent; }
    .pull, :global(.blk:hover) .pull, :global(.blk:focus-within) .pull { visibility: hidden; }
    .thumb.sizing { outline-color: var(--acc); }
    .thumb.sizing .pull { visibility: visible; right: 0; top: auto; bottom: 0; width: 44px; height: 44px; }
    .thumb.sizing .pull::after { right: 8px; top: auto; bottom: 8px; width: 18px; height: 18px; transform: none; border-radius: 50%; }
  }
</style>
