<script lang="ts">
  import { sizeLabel } from '../lib/files';
  import { uploads } from '../stores/uploads.svelte';
  import Bar from '../ui/Bar.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';

  interface Props {
    up: string;
    /** 지우거나 멈출 수 있을 때 */
    onremove?: () => void;
  }
  let { up, onremove }: Props = $props();

  const u = $derived(uploads.get(up));
  const failed = $derived(u?.state === 'failed');
  const note = $derived.by(() => {
    if (!u) return '올리지 않았어요';
    if (u.state === 'failed') return u.why;
    if (u.state === 'held') return '연결되면 이어서 올려요';
    if (u.state === 'waiting') return '차례를 기다리는 중';
    return u.part < 1 ? `${Math.round(u.part * 100)}%` : '마무리하는 중';
  });
</script>

<div class="up">
  <Icon name="paperclip" />
  <div class="grow">
    <div class="head">
      <span class="name">{u?.file.name ?? '파일'}</span>
      {#if u}<span class="sub num size">{sizeLabel(u.file.size)}</span>{/if}
      <span class="num note" class:danger={failed} class:sub={!failed} role="status">{note}</span>
    </div>
    {#if u && !failed}<Bar label="{u.file.name} 올리는 중" value={u.state === 'sending' && u.part >= 1 ? null : u.part} />{/if}
  </div>
  {#if failed && u?.again}<Button small onclick={() => u && uploads.retry(u)}>다시 시도</Button>{/if}
  {#if onremove}<Button small variant="ghost" onclick={onremove}>{u && !failed ? '취소' : '지우기'}</Button>{/if}
</div>

<style>
  .up { display: flex; align-items: center; gap: 12px; min-height: 54px; padding: 8px 10px 8px 14px; border: 1px solid var(--line); border-radius: var(--r); background: var(--panel); font-size: var(--fs-menu); }
  .head { display: flex; align-items: baseline; gap: 10px; }
  .head + :global(.bar) { margin-top: 5px; }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .size { flex-shrink: 0; font-size: var(--fs-small); }
  .note { margin-left: auto; flex-shrink: 0; font-size: var(--fs-small); }
</style>
