<script lang="ts">
  import Bar from './Bar.svelte';
  import Button from './Button.svelte';

  interface Props {
    text: string;
    /** 지금 하고 있는 일 */
    note: string;
    value: number | null;
    oncancel: () => void;
  }
  let { text, note, value, oncancel }: Props = $props();
</script>

<div class="box">
  <div class="text">{text}</div>
  <Bar {value} label="처리 중" />
  <div class="row">
    <span class="grow" role="status">{note}</span>
    <span class="key">Esc</span>
    <Button variant="ghost" small onclick={oncancel}>취소</Button>
  </div>
</div>

<style>
  .box { border: 1.5px solid var(--ink); border-radius: 12px; padding: 14px 18px 10px; background: var(--panel); }
  .text { margin-bottom: 14px; white-space: pre-wrap; }
  .row { display: flex; align-items: center; gap: 8px; margin-top: 6px; font-size: var(--fs-menu); color: var(--sub); }
  .row :global(button) { margin-right: -12px; }
</style>
