<script lang="ts">
  import type { Notice } from '../stores/toast.svelte';
  import Button from './Button.svelte';

  let { notice, onaction }: { notice: Notice; onaction: () => void } = $props();
</script>

<div class="pop">
  <span class="grow">{notice.message}</span>
  {#if notice.action}<Button onclick={onaction}>{notice.action.label}</Button>{/if}
</div>

<style>
  .pop { display: flex; align-items: center; gap: 14px; min-height: 60px; padding: 9px 10px 9px 18px; }
  .pop span:last-child { padding-right: 8px; }
</style>
