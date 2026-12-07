<script lang="ts">
  import { fileUrl, isImage, opensInline, prepare, saveClick, saveUrl, sizeLabel, type FileMeta } from '../lib/files';
  import { view } from '../stores/viewer.svelte';
  import Icon from '../ui/Icon.svelte';

  interface Props {
    id: string;
    file: FileMeta | undefined;
    /** 한 줄을 차지하는 파일 블럭 */
    block?: boolean;
    /** 받기를 곁에 둔 자리. 편집 화면에서는 블럭이 초점을 갖는다 */
    alone?: boolean;
  }
  let { id, file, block = false, alone = false }: Props = $props();

  const icon = $derived(!block ? 'paperclip' : !file ? 'file' : isImage(file) ? 'image' : file.mime === 'application/pdf' ? 'file-pdf' : 'file');
  const tabindex = $derived(alone ? -1 : undefined);
</script>

{#snippet body()}
  <Icon name={icon} size={block ? 20 : 15} />
  <span class="name">{file?.name ?? '없는 파일'}</span>
  {#if file}<span class="size">{sizeLabel(file.size)}</span>{/if}
{/snippet}

<span class="file" class:chip={block}>
  {#if !file}
    <span class="main">{@render body()}</span>
  {:else if opensInline(file)}
    <a
      class="main"
      href={fileUrl(id)}
      target="_blank"
      rel="noopener noreferrer"
      draggable="false"
      {tabindex}
      data-file={isImage(file) ? id : undefined}
      onclick={isImage(file) ? view : undefined}>{@render body()}</a
    >
    {#if !alone}<a class="save" href={saveUrl(id)} download={file.name} draggable="false" aria-label="{file.name} 받기" onpointerdown={() => prepare(id, file.name)} onclick={(e) => saveClick(e, id, file.name)}><Icon name="download-simple" size={block ? 18 : 14} /></a>{/if}
  {:else}
    <a class="main" href={saveUrl(id)} download={file.name} draggable="false" {tabindex} onpointerdown={() => prepare(id, file.name)} onclick={(e) => saveClick(e, id, file.name)}>{@render body()}</a>
  {/if}
</span>

<style>
  .file { display: inline-flex; align-items: stretch; max-width: 100%; vertical-align: middle; overflow: hidden; }
  .file.chip { padding: 0; gap: 0; }
  .file:not(.chip) { border: 1px solid var(--line); border-radius: 6px; font-size: 0.9rem; }
  .main { display: inline-flex; align-items: center; gap: 6px; min-width: 0; padding: 1px 8px; }
  .chip .main { gap: 8px; padding: 6px 12px; }
  .save { display: inline-flex; align-items: center; padding: 0 7px; border-left: 1px solid var(--line); color: var(--sub); flex-shrink: 0; }
  a { transition: background-color var(--t-fast) var(--ease); }
  .chip .save { padding: 0 11px; }
  a:focus-visible { outline-offset: -2px; border-radius: 6px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { color: var(--sub); flex-shrink: 0; font-size: 0.83rem; }
  @media (hover: hover) {
    a:hover { background: var(--sel); }
  }
  @media (pointer: coarse), (max-width: 1023.98px) {
    .main, .chip .main { min-height: 44px; padding: 0 12px; }
    .save, .chip .save { min-width: 44px; justify-content: center; }
    .file:not(.chip) { border-radius: 8px; }
  }
</style>
