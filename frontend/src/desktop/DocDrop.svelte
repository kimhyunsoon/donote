<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { MdDoc } from '../lib/doc';
  import { uploadToDoc } from '../stores/attach';
  import { droppedFiles, hasFiles } from './drag';

  let { doc, children }: { doc: MdDoc; children: Snippet } = $props();

  interface Place {
    line: number;
    top: number;
    left: number;
    width: number;
  }

  let root: HTMLElement | undefined = $state();
  let place = $state.raw<Place | null>(null);

  /** 가장 가까운 블록 사이. 제목 앞에는 놓지 못한다 */
  function placeAt(y: number): Place | null {
    const blocks = [...(root?.querySelectorAll<HTMLElement>('article > [data-end]') ?? [])];
    let at = blocks[0];
    if (!root || !at) return null;
    for (const b of blocks.slice(1)) {
      const r = b.getBoundingClientRect();
      if (r.top + r.height / 2 > y) break;
      at = b;
    }
    const box = at.getBoundingClientRect();
    const outer = root.getBoundingClientRect();
    return { line: Number(at.dataset.end), top: box.bottom - outer.top + 4, left: box.left - outer.left, width: box.width };
  }

  function ondragover(e: DragEvent): void {
    if (!hasFiles(e)) return;
    place = placeAt(e.clientY);
    if (!place || !e.dataTransfer) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  }

  function ondragleave(e: DragEvent): void {
    if (!root?.contains(e.relatedTarget as Node | null)) place = null;
  }

  function ondrop(e: DragEvent): void {
    if (!hasFiles(e)) return;
    e.preventDefault();
    const at = placeAt(e.clientY);
    place = null;
    if (at) void uploadToDoc(doc, at.line, droppedFiles(e));
  }
</script>

<div class="drop" class:on={place !== null} bind:this={root} {ondragover} {ondragleave} {ondrop} role="presentation">
  {@render children()}
  {#if place}<div class="line" style:top="{place.top}px" style:left="{place.left}px" style:width="{place.width}px"></div>{/if}
</div>

<style>
  .drop { position: relative; min-height: 100%; }
  .line { position: absolute; height: 3px; border-radius: 2px; background: var(--focus); pointer-events: none; }
</style>
