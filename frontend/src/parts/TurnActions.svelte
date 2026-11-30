<script lang="ts">
  import { isActive, type Job } from '../lib/chat';
  import { chat } from '../stores/chat.svelte';

  interface Props {
    job: Job;
    /** 이 대화의 마지막 요청인지. 다시 하기는 여기에만 둔다 */
    last: boolean;
    /** 변경 내용이 펼쳐져 있는지 */
    open?: boolean;
    onchanges: () => void;
  }
  let { job, last, open = false, onchanges }: Props = $props();

  let asking = $state(false);
  let busy = $state(false);

  const retryable = $derived(last && ['conflict', 'failed', 'cancelled'].includes(job.status));

  async function act(f: () => Promise<void>): Promise<void> {
    busy = true;
    asking = false;
    await f();
    busy = false;
  }
</script>

{#if isActive(job)}
  <div class="actions">
    <button class="btn-line" disabled={busy} onclick={() => void act(() => chat.cancel(job))}>취소</button>
  </div>
{:else if retryable}
  <div class="actions">
    <button class="btn-line" disabled={busy} onclick={() => void act(() => chat.retry(job))}>다시 하기</button>
  </div>
{:else if job.changed}
  <div class="actions">
    <button class="btn-line" aria-expanded={open} onclick={onchanges}>{open ? '변경 접기' : '변경 보기'}</button>
    {#if job.status === 'reverted'}
      <span class="sub">되돌렸어요</span>
    {:else if asking}
      <span class="sub">이 변경을 되돌릴까요?</span>
      <button class="btn-line" disabled={busy} onclick={() => void act(() => chat.revert(job))}>되돌리기</button>
      <button class="btn-line" onclick={() => (asking = false)}>그만두기</button>
    {:else}
      <button class="btn-line" disabled={busy} onclick={() => (asking = true)}>되돌리기</button>
    {/if}
  </div>
  {#if chat.refused[job.id] && job.status !== 'reverted'}<p class="refused" role="status">{chat.refused[job.id]}</p>{/if}
{/if}

<style>
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .btn-line { min-height: 34px; padding: 0 12px; font-size: 0.9rem; font-weight: 500; }
  .btn-line:hover:not(:disabled) { background: var(--hover); }
  .sub { font-size: 0.9rem; }
  .refused { margin-top: 6px; font-size: 0.9rem; color: var(--danger); }
  @media (pointer: coarse), (max-width: 1023.98px) {
    .btn-line { min-height: 44px; padding: 0 16px; }
  }
</style>
