<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import { dateLabel } from '../lib/dates';

  /** at 은 마지막으로 성공한 한국 시각 */
  interface Backup {
    on: boolean;
    at: string | null;
  }

  let backup = $state.raw<Backup | null>(null);
  let failed = $state(false);

  const label = $derived.by(() => {
    if (failed) return '지금은 확인할 수 없어요';
    if (backup === null) return '확인하는 중';
    if (backup.at !== null) return dateLabel(backup.at);
    return backup.on ? '아직 백업하지 못했어요' : '백업하지 않아요';
  });

  async function load(): Promise<void> {
    failed = false;
    try {
      backup = await api<Backup>('/api/backup');
    } catch {
      failed = true;
    }
  }

  onMount(() => void load());
</script>

<div class="row">
  <span>마지막 백업</span>
  <div class="state" role="status">
    <span>{label}</span>
    {#if failed}<button class="btn-line" onclick={() => void load()}>다시 확인</button>{/if}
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
  .btn-line { white-space: nowrap; color: var(--text); }
</style>
