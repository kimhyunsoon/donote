<script lang="ts">
  import Button from './Button.svelte';

  interface Props {
    /** 무엇을 했는지 */
    message: string;
    /** 덧붙일 말 */
    note?: string;
    bad?: boolean;
    /** 없으면 버튼을 두지 않는다 */
    action?: string;
    /** 누른 일을 하는 중 */
    busy?: boolean;
    onaction?: () => void;
    onclose: () => void;
  }
  let { message, note = '', bad = false, action, busy = false, onaction, onclose }: Props = $props();
</script>

<div class="pop" role="status">
  <div class="grow">
    <p class="text" class:danger={bad}>{message}</p>
    {#if note}<p class="note">{note}</p>{/if}
  </div>
  {#if action}<Button small disabled={busy} onclick={onaction}>{action}</Button>{/if}
  <Button small variant="ghost" icon="x" aria-label="닫기" onclick={onclose} />
</div>

<style>
  .pop { display: flex; align-items: center; gap: 6px; min-height: 60px; padding: 10px 8px 10px 18px; }
  .text { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 4; line-clamp: 4; overflow: hidden; overflow-wrap: anywhere; padding-right: 8px; font-size: var(--fs-menu); white-space: pre-line; }
  .note { font-size: var(--fs-small); color: var(--sub); }
</style>
