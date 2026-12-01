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
  .thumb { display: block; max-width: 100%; cursor: zoom-in; border-radius: var(--r); }
  img { display: block; max-width: 100%; height: auto; border-radius: var(--r); background: var(--panel); }
</style>
