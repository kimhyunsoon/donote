<script lang="ts">
  import { leave, rise } from '../lib/motion';
  import type { Editor } from '../stores/editor.svelte';
  import Button from '../ui/Button.svelte';

  let { editor }: { editor: Editor } = $props();

  const text = $derived(
    editor.state === 'failed'
      ? '아직 저장하지 못했어요. 쓴 글은 이 화면에 남아 있어요'
      : editor.state === 'rejected'
        ? '저장할 수 없는 글이 있어요. 줄이거나 나눠서 써 주세요'
        : editor.state === 'gone'
          ? '다른 곳에서 지워졌거나 열 수 없게 된 페이지예요. 쓴 글은 이 화면에만 남아 있어요'
          : '',
  );
</script>

<div class="area" role="status">
  {#if text !== ''}
    <div class="pop" in:rise out:leave>
      <span class="grow">{text}</span>
      {#if editor.state !== 'gone'}<Button small onclick={() => void editor.flush()}>다시 저장</Button>{/if}
    </div>
  {/if}
</div>

<style>
  .area { position: sticky; top: 10px; z-index: 40; height: 0; }
  .pop { display: flex; align-items: center; gap: 12px; padding: 8px 8px 8px 16px; font-size: var(--fs-menu); }
</style>
