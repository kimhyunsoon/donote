<script lang="ts">
  import { fileUrl, isImage, opensInline, sizeLabel, type FileMeta } from '../lib/files';
  import Icon from '../ui/Icon.svelte';

  interface Props {
    id: string;
    file: FileMeta | undefined;
    /** 한 줄을 차지하는 파일 블럭 */
    block?: boolean;
  }
  let { id, file, block = false }: Props = $props();

  const icon = $derived(!block ? 'paperclip' : !file ? 'file' : isImage(file) ? 'image' : file.mime === 'application/pdf' ? 'file-pdf' : 'file');
</script>

{#snippet body()}
  <Icon name={icon} size={block ? 20 : 15} />
  <span class="name">{file?.name ?? '없는 파일'}</span>
  {#if file}<span class="size">{sizeLabel(file.size)}</span>{/if}
{/snippet}

{#if !file}
  <span class="file" class:chip={block}>{@render body()}</span>
{:else if opensInline(file)}
  <a class="file" class:chip={block} href={fileUrl(id)} target="_blank" rel="noopener noreferrer">{@render body()}</a>
{:else}
  <a class="file" class:chip={block} href={fileUrl(id)} download={file.name}>{@render body()}</a>
{/if}

<style>
  .file:not(.chip) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    padding: 1px 8px;
    border: 1px solid var(--line);
    border-radius: 6px;
    font-size: 0.9rem;
    vertical-align: middle;
  }
  a.file:hover { background: var(--sel); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { color: var(--sub); flex-shrink: 0; font-size: 0.83rem; }
  @media (pointer: coarse), (max-width: 1023.98px) {
    a.file { min-height: 44px; padding: 0 12px; border-radius: 8px; }
  }
</style>
