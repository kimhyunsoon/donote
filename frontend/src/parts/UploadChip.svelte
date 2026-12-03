<script lang="ts">
  import { uploads } from '../stores/uploads.svelte';
  import Icon from '../ui/Icon.svelte';

  let { up }: { up: string } = $props();

  const u = $derived(uploads.get(up));
  const failed = $derived(u?.state === 'failed');
  const note = $derived(!u ? '올리지 않았어요' : failed ? u.why : u.state === 'sending' ? `${Math.round(u.part * 100)}%` : u.state === 'held' ? '연결을 기다리는 중' : '기다리는 중');
</script>

<span class="up">
  <i style:width="{u && !failed ? Math.round(u.part * 100) : 0}%"></i>
  <Icon name="paperclip" size={15} /><span class="name">{u?.file.name ?? '파일'}</span><span class="num note" class:danger={failed}>{note}</span>
  {#if failed && u?.again}<button type="button" onclick={() => u && uploads.retry(u)}>다시 시도</button>{/if}
</span>

<style>
  .up { position: relative; display: inline-flex; align-items: center; gap: 6px; max-width: 100%; padding: 1px 8px; border: 1px solid var(--line); border-radius: 6px; font-size: 0.9rem; vertical-align: middle; overflow: hidden; }
  i { position: absolute; left: 0; bottom: 0; height: 2px; background: var(--ink); transition: width var(--t) var(--ease); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .note { color: var(--sub); flex-shrink: 0; font-size: 0.83rem; }
  .note.danger { color: var(--danger); }
  button { flex-shrink: 0; text-decoration: underline; font-size: 0.83rem; }
</style>
