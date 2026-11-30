<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';

  type State = 'ready' | 'login' | 'unreachable';

  const LABELS: Record<State, string> = {
    ready: '연결됐어요',
    login: '다시 로그인이 필요해요',
    unreachable: '지금은 확인할 수 없어요',
  };

  let state = $state<State | null>(null);

  async function load(): Promise<void> {
    state = null;
    try {
      state = (await api<{ state: State }>('/api/claude')).state;
    } catch {
      state = 'unreachable';
    }
  }

  onMount(() => void load());
</script>

<div class="row">
  <span>Claude 연결</span>
  <div class="state" role="status">
    <span class:bad={state === 'login'}>{state === null ? '확인하는 중' : LABELS[state]}</span>
    {#if state === 'unreachable'}<button class="btn-line" onclick={() => void load()}>다시 확인</button>{/if}
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    min-height: 69px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }
  .row > span { white-space: nowrap; }
  .state { display: flex; align-items: center; gap: 12px; text-align: right; color: var(--text-sub); }
  .bad { color: var(--danger); }
  .btn-line { white-space: nowrap; color: var(--text); }
</style>
