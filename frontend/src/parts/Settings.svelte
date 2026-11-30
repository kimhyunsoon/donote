<script lang="ts">
  import { ApiError } from '../lib/api';
  import { logout } from '../lib/auth';
  import { session } from '../stores/session.svelte';
  import { toast } from '../stores/toast.svelte';
  import BackupStatus from './BackupStatus.svelte';
  import ClaudeStatus from './ClaudeStatus.svelte';
  import ThemePicker from './ThemePicker.svelte';
  import UnusedFiles from './UnusedFiles.svelte';

  async function leave(): Promise<void> {
    try {
      await logout();
    } catch (e) {
      toast.show(e instanceof ApiError ? e.message : '로그아웃하지 못했어요');
    }
  }
</script>

<div class="row">
  <span>테마</span>
  <ThemePicker />
</div>
<div class="row">
  <span>{session.username}</span>
  <button class="btn-line" onclick={() => void leave()}>로그아웃</button>
</div>
<ClaudeStatus />
<BackupStatus />
<UnusedFiles />

<style>
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }
</style>
