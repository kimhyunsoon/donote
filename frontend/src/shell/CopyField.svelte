<script lang="ts">
  import { toast } from '../stores/toast.svelte';
  import Button from '../ui/Button.svelte';

  // 고칠 수 없는 글과 복사 단추. mono 는 고정폭으로 줄을 바꿔 다 보인다
  let { label, value, mono = false }: { label: string; value: string; mono?: boolean } = $props();

  let field: HTMLElement | undefined = $state();

  function select(): void {
    if (field instanceof HTMLInputElement) return field.select();
    if (!field) return;
    const range = document.createRange();
    range.selectNodeContents(field);
    getSelection()?.removeAllRanges();
    getSelection()?.addRange(range);
  }

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(value);
      toast.show('복사했어요.');
    } catch {
      select();
      toast.show('복사하지 못했어요. 골라서 복사해 주세요.');
    }
  }
</script>

<div class="copy" class:mono>
  {#if mono}
    <code bind:this={field} aria-label={label}>{value}</code>
  {:else}
    <input bind:this={field} readonly {value} aria-label={label} onfocus={(e) => e.currentTarget.select()} />
  {/if}
  <Button small onclick={() => void copy()}>복사</Button>
</div>

<style>
  .copy { display: flex; align-items: flex-start; gap: 8px; min-width: 0; }
  .copy:not(.mono) { align-items: center; }
  input, code { flex: 1; min-width: 0; min-height: var(--tap); padding: 0 10px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font-size: var(--fs-small); }
  code { display: block; padding: 9px 10px; font-family: var(--mono); line-height: 1.5; white-space: pre-wrap; word-break: break-all; user-select: all; }
  input:focus-visible { outline: 2px solid var(--focus); outline-offset: -1px; }
</style>
