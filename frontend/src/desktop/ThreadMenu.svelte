<script lang="ts">
  import Icon from '../parts/Icon.svelte';
  import { chat } from '../stores/chat.svelte';

  let open = $state(false);
  let root: HTMLElement | undefined = $state();

  function outside(e: PointerEvent): void {
    if (open && !root?.contains(e.target as Node)) open = false;
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || !open) return;
    e.preventDefault();
    open = false;
    root?.querySelector('button')?.focus();
  }

  function pick(id: number): void {
    open = false;
    if (id !== chat.threadId) void chat.open(id);
  }
</script>

<svelte:window onpointerdown={outside} />

<div class="root" bind:this={root} {onkeydown} role="presentation">
  <button class="tool" aria-label="대화 목록" title="대화 목록" aria-expanded={open} onclick={() => (open = !open)}><Icon name="list" size={18} /></button>
  {#if open}
    <div class="panel" role="dialog" aria-label="대화 목록">
      {#each chat.threads as t (t.id)}
        <button class="one" class:on={t.id === chat.threadId} aria-current={t.id === chat.threadId} onclick={() => pick(t.id)}>
          <span>{t.title}</span>
          {#if chat.active.some((j) => j.threadId === t.id)}<span class="busy">처리 중</span>{/if}
        </button>
      {:else}
        <p>아직 대화가 없어요</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  .root { position: relative; }
  .tool { width: 36px; height: 36px; display: grid; place-items: center; border-radius: 8px; color: var(--text-sub); }
  .tool:hover, .tool[aria-expanded='true'] { background: var(--hover); }
  .panel {
    position: absolute;
    top: calc(100% + 4px);
    right: -76px;
    z-index: 15;
    width: 280px;
    max-height: 60vh;
    overflow-y: auto;
    padding: 4px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg);
    box-shadow: var(--shadow);
  }
  .one { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 38px; padding: 6px 10px; border-radius: 8px; text-align: left; }
  .one:hover { background: var(--hover); }
  .one.on { background: var(--active); font-weight: 600; }
  .one span:first-child { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .busy { flex-shrink: 0; font-size: 0.83rem; color: var(--focus); }
  p { padding: 8px 10px; color: var(--text-sub); }
  @media (pointer: coarse) {
    .tool { width: 44px; height: 44px; }
    .one { min-height: 44px; }
    .panel { right: -92px; }
  }
</style>
