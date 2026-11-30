<script lang="ts">
  import { fileUrl, opensInline, sizeLabel, type FileMeta } from '../lib/doc';
  import Icon from './Icon.svelte';

  interface Props {
    id: string;
    file: FileMeta | undefined;
    /** 링크 안에 있으면 따로 열지 않는다 */
    linked?: boolean;
  }
  let { id, file, linked = false }: Props = $props();
</script>

{#snippet body()}
  <Icon name="file" size={15} />
  <span class="name">{file?.name ?? '없는 파일'}</span>
  {#if file}<span class="size">{sizeLabel(file.size)}</span>{/if}
{/snippet}

{#if !file || linked}
  <span class="file">{@render body()}</span>
{:else if opensInline(file)}
  <a class="file" href={fileUrl(id)} target="_blank" rel="noopener noreferrer">{@render body()}</a>
{:else}
  <a class="file" href={fileUrl(id)} download={file.name}>{@render body()}</a>
{/if}

<style>
  .file {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    padding: 1px 8px;
    border: 1px solid var(--border);
    border-radius: 6px;
    font-size: 0.9rem;
    vertical-align: middle;
  }
  a.file:hover { background: var(--hover); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { color: var(--text-sub); flex-shrink: 0; font-size: 0.83rem; }
  @media (pointer: coarse), (max-width: 1023.98px) {
    a.file { min-height: 44px; padding: 0 12px; border-radius: 8px; }
  }
</style>
