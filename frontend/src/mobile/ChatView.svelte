<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { followBottom } from '../lib/follow';
  import Changes from '../parts/Changes.svelte';
  import Icon from '../parts/Icon.svelte';
  import { chat } from '../stores/chat.svelte';
  import ChatTurn from './ChatTurn.svelte';
  import Sheet from './Sheet.svelte';

  let showing = $state<number | null>(null);
  let log: HTMLElement | undefined = $state();

  const last = $derived(chat.jobs.at(-1));
  const title = $derived(chat.threads.find((t) => t.id === chat.threadId)?.title ?? '새 대화');

  let follow: ReturnType<typeof followBottom> | undefined;

  onMount(() => {
    const scroller = log?.closest('main');
    if (!log || !scroller) return;
    follow = followBottom(scroller, log);
    return follow.stop;
  });

  // 대화를 열거나 새로 시키면 마지막 요청이 보이게 한다
  $effect(() => {
    void chat.threadId;
    void chat.jobs.length;
    void tick().then(() => follow?.jump());
  });

  // 대화에서 보고 있으면 끝난 것을 따로 알리지 않는다
  $effect(() => {
    if (chat.finished?.threadId === chat.threadId) chat.finished = null;
  });

  let { onlist }: { onlist: () => void } = $props();
</script>

<div class="bar">
  <button class="list" onclick={onlist}><Icon name="list" size={20} /><span>{title}</span></button>
  <button class="fresh" onclick={() => chat.start()}><Icon name="plus" size={18} />새 대화</button>
</div>
<div class="log" bind:this={log}>
  {#if chat.state === 'error'}
    <div class="note">
      <p>{chat.error}</p>
      <button class="btn-line" onclick={() => void chat.load()}>다시 시도</button>
    </div>
  {:else if chat.state === 'ready' && chat.jobs.length === 0}
    <p class="note">{chat.threads.length === 0 ? '아직 대화가 없어요' : '새 대화예요. 무엇을 할지 적어 주세요'}</p>
  {:else}
    {#each chat.jobs as job (job.id)}<ChatTurn {job} last={job === last} onchanges={(id) => (showing = id)} />{/each}
  {/if}
</div>
{#if showing !== null}
  {@const id = showing}
  <Sheet title="변경 내용" onclosed={() => (showing = null)}><Changes jobId={id} /></Sheet>
{/if}

<style>
  .bar { position: sticky; top: 0; z-index: 5; display: flex; align-items: center; gap: 8px; padding: 4px 16px 8px; background: var(--bg); border-bottom: 1px solid var(--border); }
  .list { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; min-height: 44px; text-align: left; font-weight: 600; }
  .list span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fresh { display: flex; align-items: center; gap: 6px; flex-shrink: 0; min-height: 44px; padding: 0 14px; border: 1px solid var(--border); border-radius: 22px; }
  .log { max-width: 720px; margin: 0 auto; padding: 0 20px 12px; }
  .note { padding: 22vh 0 0; text-align: center; color: var(--text-sub); }
  .note .btn-line { margin-top: 14px; color: var(--text); }
</style>
