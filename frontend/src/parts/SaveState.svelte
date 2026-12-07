<script lang="ts">
  import { leave } from '../lib/motion';
  import type { Editor } from '../stores/editor.svelte';
  import Icon from '../ui/Icon.svelte';

  let { editor }: { editor: Editor } = $props();

  const text = $derived(
    editor.state === 'failed'
      ? '아직 저장하지 못했어요'
      : editor.state === 'rejected'
        ? '저장할 수 없는 글이 있어요'
        : editor.state === 'gone'
          ? '없어진 페이지예요'
          : '',
  );

  /** 끈 알림. 다른 알림이 생기면 다시 보인다 */
  let closed = $state('');

  $effect(() => {
    if (text !== closed) closed = '';
  });
</script>

<div class="area" role="status">
  {#if text !== '' && text !== closed}
    <div class="pop" out:leave>
      <span class="grow">{text}</span>
      <button type="button" class="close" aria-label="알림 끄기" onclick={() => (closed = text)}><Icon name="x" size={18} /></button>
    </div>
  {/if}
</div>

<style>
  .area { position: sticky; top: 10px; z-index: 40; height: 0; }
  .pop { display: flex; align-items: center; gap: 8px; padding: 4px 4px 4px 16px; font-size: var(--fs-menu); transform-origin: 50% 0; animation: pop-in var(--t-pop) var(--ease-pop); }
  .close { display: grid; place-items: center; width: var(--tap); height: var(--tap); border-radius: var(--r); color: var(--sub); flex-shrink: 0; transition: background-color var(--t-fast) var(--ease); }
  @media (hover: hover) {
    .close:hover { background: var(--sel); color: var(--ink); }
  }
</style>
