<script lang="ts">
  import { nowDoing } from '../lib/chat';
  import Icon from '../parts/Icon.svelte';
  import { chat } from '../stores/chat.svelte';
  import { router } from '../stores/route.svelte';

  const running = $derived(chat.active[0]);
  const ended = $derived(running ? null : chat.finished);
  const text = $derived(running ? nowDoing(running) : (ended?.error ?? '답변이 왔어요'));

  async function open(): Promise<void> {
    const job = running ?? ended;
    chat.finished = null;
    router.go({ name: 'chat' });
    if (job && job.threadId !== chat.threadId) await chat.open(job.threadId);
  }
</script>

{#if running || ended}
  <div class="bar" role="status">
    <button class="open" onclick={() => void open()}>
      {#if running}<span class="spin" aria-hidden="true"></span>{:else}<Icon name={ended?.error ? 'close' : 'check'} size={18} />{/if}
      <span class="text">{text}</span>
      <span class="go">보기</span>
    </button>
    {#if ended}<button class="close" aria-label="닫기" onclick={() => (chat.finished = null)}><Icon name="close" size={16} /></button>{/if}
  </div>
{/if}

<style>
  .bar { display: flex; align-items: center; margin: 0 max(16px, env(safe-area-inset-right)) 0 max(16px, env(safe-area-inset-left)); border-radius: 14px; background: var(--solid); color: var(--on-solid); }
  .open { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; min-height: 46px; padding: 0 16px; text-align: left; font-size: 0.93rem; }
  .text { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .go { flex-shrink: 0; font-weight: 700; }
  .close { width: 46px; height: 46px; display: grid; place-items: center; flex-shrink: 0; }
  .spin { width: 16px; height: 16px; flex-shrink: 0; border: 2px solid color-mix(in srgb, var(--on-solid) 35%, transparent); border-top-color: var(--on-solid); border-radius: 50%; animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
