<script lang="ts">
  import { chat } from '../stores/chat.svelte';
  import Sheet from './Sheet.svelte';

  let { onclosed }: { onclosed: () => void } = $props();
  let sheet: Sheet | undefined = $state();

  function pick(id: number): void {
    if (id !== chat.threadId) void chat.open(id);
    sheet?.close();
  }
</script>

<Sheet bind:this={sheet} title="대화 목록" {onclosed}>
  {#each chat.threads as t (t.id)}
    <button class:on={t.id === chat.threadId} aria-current={t.id === chat.threadId} onclick={() => pick(t.id)}>
      <span class="title">{t.title}</span>
      {#if chat.active.some((j) => j.threadId === t.id)}<span class="busy">처리 중</span>{/if}
    </button>
  {:else}
    <p class="sub">아직 대화가 없어요</p>
  {/each}
</Sheet>

<style>
  button { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 52px; padding: 8px 4px; border-bottom: 1px solid var(--border); text-align: left; }
  .on { font-weight: 700; }
  .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .busy { flex-shrink: 0; font-size: 0.87rem; color: var(--focus); }
  p { padding: 12px 4px; }
</style>
