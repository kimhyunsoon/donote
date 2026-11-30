<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { followBottom } from '../lib/follow';
  import Icon from '../parts/Icon.svelte';
  import PromptInput from '../parts/PromptInput.svelte';
  import { chat } from '../stores/chat.svelte';
  import ChatTurn from './ChatTurn.svelte';
  import ThreadMenu from './ThreadMenu.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let input: PromptInput | undefined = $state();
  let log: HTMLElement | undefined = $state();

  const last = $derived(chat.jobs.at(-1));

  export function focus(): void {
    input?.focus();
  }

  let body: HTMLElement | undefined = $state();
  let follow: ReturnType<typeof followBottom> | undefined;

  onMount(() => {
    if (!log || !body) return;
    follow = followBottom(log, body);
    return follow.stop;
  });

  // 대화를 열거나 새로 시키면 마지막 요청이 보이게 한다
  $effect(() => {
    void chat.threadId;
    void chat.jobs.length;
    void tick().then(() => follow?.jump());
  });

  // 대화 칸에서 보고 있으면 끝난 것을 따로 알리지 않는다
  $effect(() => {
    if (chat.finished?.threadId === chat.threadId) chat.finished = null;
  });

  function fresh(): void {
    chat.start();
    input?.focus();
  }
</script>

<div class="chat">
  <header>
    <h2>대화</h2>
    <ThreadMenu />
    <button class="tool" aria-label="새 대화" title="새 대화" onclick={fresh}><Icon name="plus" size={18} /></button>
    <button class="tool" aria-label="대화 닫기" title="닫기" onclick={onclose}><Icon name="close" size={18} /></button>
  </header>
  <div class="log" bind:this={log}>
    <div class="body" bind:this={body}>
    {#if chat.state === 'error'}
      <div class="note">
        <p class="sub">{chat.error}</p>
        <button class="btn-line" onclick={() => void chat.load()}>다시 시도</button>
      </div>
    {:else if chat.state === 'ready' && chat.jobs.length === 0}
      <div class="note"><p class="sub">{chat.threads.length === 0 ? '아직 대화가 없어요' : '새 대화예요. 무엇을 할지 적어 주세요'}</p></div>
    {:else}
      {#each chat.jobs as job (job.id)}<ChatTurn {job} last={job === last} />{/each}
    {/if}
    </div>
  </div>
  <div class="input"><PromptInput bind:this={input} rows={4} /></div>
</div>

<style>
  .chat { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 2px; height: 52px; padding: 0 8px 0 16px; flex-shrink: 0; }
  h2 { flex: 1; font-size: 1rem; font-weight: 600; }
  .tool { width: 36px; height: 36px; display: grid; place-items: center; border-radius: 8px; color: var(--text-sub); }
  .tool:hover { background: var(--hover); }
  .log { flex: 1; min-height: 0; overflow-y: auto; padding: 8px 16px 16px; }
  .body { min-height: 100%; display: flex; flex-direction: column; gap: 24px; }
  .note { margin: auto; display: flex; flex-direction: column; align-items: center; gap: 14px; text-align: center; }
  .input { padding: 12px; }
  @media (pointer: coarse) {
    .tool { width: 44px; height: 44px; }
  }
</style>
