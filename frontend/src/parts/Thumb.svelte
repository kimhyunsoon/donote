<script lang="ts">
  import { fileUrl, type FileMeta } from '../lib/files';
  import { view } from '../stores/viewer.svelte';

  interface Props {
    id: string;
    file: FileMeta;
    width: number | undefined;
    /** 편집 화면에서는 블럭이 초점을 갖는다 */
    tabindex?: number;
    img?: HTMLImageElement;
    onfail: () => void;
  }
  let { id, file, width, tabindex, img = $bindable(), onfail }: Props = $props();
</script>

<!-- 가로와 세로를 알면 뜨기 전에도 자리를 차지한다 -->
<a class="thumb" href={fileUrl(id)} target="_blank" rel="noopener noreferrer" draggable="false" data-file={id} aria-label="{file.name} 크게 보기" {tabindex} onclick={view}>
  <img bind:this={img} src={fileUrl(id)} alt={file.name} loading="lazy" draggable="false" width={file.width ?? undefined} height={file.height ?? undefined} style:width={width ? `${width}px` : undefined} onerror={onfail} />
</a>

<style>
  .thumb { position: relative; display: block; max-width: 100%; cursor: zoom-in; }
  /* 화면을 찍은 사진에 함께 찍힌 진한 테두리를 덮는다. 원본과 크게 보기는 그대로다 */
  .thumb::after { content: ''; position: absolute; inset: 0; border: 1px solid var(--edge); pointer-events: none; }
  img { display: block; max-width: 100%; height: auto; }
</style>
