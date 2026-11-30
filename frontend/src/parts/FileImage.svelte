<script lang="ts">
  import { fileUrl, isImage, type FileMeta } from '../lib/doc';
  import FileChip from './FileChip.svelte';

  interface Props {
    id: string;
    file: FileMeta | undefined;
    alt: string;
    linked?: boolean;
  }
  let { id, file, alt, linked = false }: Props = $props();

  // 읽지 못한 이미지는 파일로 보인다
  let failed = $state<string | null>(null);
</script>

{#if !file || !isImage(file) || failed === id}
  <FileChip {id} {file} {linked} />
{:else if linked}
  <img src={fileUrl(id)} {alt} loading="lazy" onerror={() => (failed = id)} />
{:else}
  <a href={fileUrl(id)} target="_blank" rel="noopener noreferrer" aria-label="{alt || file.name} 크게 보기"><img src={fileUrl(id)} {alt} loading="lazy" onerror={() => (failed = id)} /></a>
{/if}

<style>
  a { display: inline-block; max-width: 100%; }
  img { display: block; max-width: 100%; max-height: 70vh; border-radius: 8px; }
</style>
