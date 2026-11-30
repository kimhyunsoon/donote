<script lang="ts">
  import { sizeLabel, type FileMeta } from '../lib/doc';
  import Icon from './Icon.svelte';

  let { file, label = '' }: { file: FileMeta | undefined; label?: string } = $props();
</script>

<span class="file">
  <Icon name="file" size={15} />
  <span class="name">{label || file?.name || '없는 파일'}</span>
  {#if file}<span class="size">{sizeLabel(file.size)}</span>{/if}
</span>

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
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { color: var(--text-sub); flex-shrink: 0; font-size: 0.83rem; }
</style>
