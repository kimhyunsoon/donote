<script lang="ts">
  import type { Snippet } from 'svelte';
  import Bar from './Bar.svelte';
  import Button from './Button.svelte';

  interface Props {
    /** 지금 하고 있는 일 */
    note: string;
    value: number | null;
    /** 멈추는 중이면 누를 수 없다 */
    stopping?: boolean;
    /** 취소하는 키를 보일지 */
    keyed?: boolean;
    oncancel: () => void;
    /** 요청 글 */
    children: Snippet;
  }
  let { note, value, stopping = false, keyed = true, oncancel, children }: Props = $props();
</script>

<div class="box">
  <div class="text">{@render children()}</div>
  <Bar {value} label="처리 중" />
  <div class="row">
    <span class="grow note" role="status">{#key note}<span>{stopping ? '취소하는 중' : note}</span>{/key}</span>
    {#if keyed}<span class="key">Esc</span>{/if}
    <Button variant="ghost" small disabled={stopping} onclick={oncancel}>취소</Button>
  </div>
</div>

<style>
  .box { border: 1.5px solid var(--ink); border-radius: 12px; padding: 14px 18px 10px; background: var(--panel); animation: in var(--t) var(--ease); }
  .text { margin-bottom: 14px; white-space: pre-wrap; overflow-wrap: anywhere; }
  .row { display: flex; align-items: center; gap: 8px; margin-top: 6px; font-size: var(--fs-menu); color: var(--sub); }
  .row :global(button) { margin-right: -12px; }
  .note { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .note span { animation: swap var(--t) var(--ease); }
  @keyframes in { from { border-color: transparent; background: transparent; } }
  @keyframes swap { from { opacity: 0; } }
</style>
