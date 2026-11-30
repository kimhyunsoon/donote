<script lang="ts">
  import { fileIn, type FileMeta } from '../lib/doc';
  import FileChip from './FileChip.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    /** `file:<id>` 목록 */
    value: string[];
    files: Record<string, FileMeta>;
    onset: (value: string[] | null) => void;
    onattach: () => void;
  }
  let { value, files, onset, onattach }: Props = $props();

  function remove(ref: string): void {
    const next = value.filter((v) => v !== ref);
    onset(next.length > 0 ? next : null);
  }
</script>

<div class="field">
  {#each value as ref (ref)}
    {@const f = fileIn(files, ref)}
    <div class="one">
      <FileChip id={f.id} file={f.meta} />
      <button class="off" aria-label="{f.meta?.name ?? '없는 파일'} 떼기" onclick={() => remove(ref)}><Icon name="close" size={15} /></button>
    </div>
  {/each}
  <button class="add" onclick={onattach}><Icon name="file" size={16} />파일 붙이기</button>
</div>

<style>
  .field { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; min-width: 0; white-space: normal; }
  .one { display: flex; align-items: center; gap: 2px; max-width: 100%; }
  .one > :global(.file) { min-width: 0; }
  .off { width: 32px; height: 32px; display: grid; place-items: center; flex-shrink: 0; border-radius: 8px; color: var(--text-sub); }
  .add { display: flex; align-items: center; gap: 6px; min-height: 32px; padding: 0 10px; border: 1px solid var(--border); border-radius: 8px; font-size: 0.9rem; }
  .off:hover, .add:hover { background: var(--hover); }
  @media (pointer: coarse), (max-width: 1023.98px) {
    .off { width: 44px; height: 44px; }
    .add { min-height: 44px; padding: 0 14px; }
  }
</style>
