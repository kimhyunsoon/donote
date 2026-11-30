<script lang="ts">
  import Icon from '../parts/Icon.svelte';
  import PromptInput from '../parts/PromptInput.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let input: PromptInput | undefined = $state();

  export function focus(): void {
    input?.focus();
  }
</script>

<div class="chat">
  <header>
    <h2>대화</h2>
    <button aria-label="대화 닫기" onclick={onclose}><Icon name="close" size={18} /></button>
  </header>
  <div class="log"><p class="sub">아직 대화가 없어요</p></div>
  <div class="input"><PromptInput bind:this={input} rows={4} /></div>
</div>

<style>
  .chat { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; justify-content: space-between; height: 52px; padding: 0 8px 0 16px; flex-shrink: 0; }
  h2 { font-size: 1rem; font-weight: 600; }
  header button { width: 36px; height: 36px; display: grid; place-items: center; border-radius: 8px; color: var(--text-sub); }
  header button:hover { background: var(--hover); }
  .log { flex: 1; min-height: 0; overflow-y: auto; padding: 8px 16px; display: grid; place-items: center; }
  .input { padding: 12px; }
  @media (pointer: coarse) {
    header button { width: 44px; height: 44px; }
  }
</style>
