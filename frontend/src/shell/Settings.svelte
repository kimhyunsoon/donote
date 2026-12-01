<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { logout } from '../lib/auth';
  import { dateLabel } from '../lib/dates';
  import { applyTheme, currentTheme } from '../lib/theme';
  import { prefs } from '../stores/prefs.svelte';
  import { push } from '../stores/push.svelte';
  import { session } from '../stores/session.svelte';
  import { toast } from '../stores/toast.svelte';
  import SettingsView from '../ui/SettingsView.svelte';
  import UnusedFiles from './UnusedFiles.svelte';

  type Claude = 'ready' | 'login' | 'unreachable';
  /** at 은 마지막으로 성공한 한국 시각 */
  interface Backup {
    on: boolean;
    at: string | null;
  }

  const CHECKING = '확인하는 중';
  const FAILED = '지금은 확인할 수 없어요';

  const NOTES: Partial<Record<typeof push.state, string>> = {
    blocked: '브라우저에서 알림이 막혀 있어요',
    unsupported: '이 브라우저에서는 받을 수 없어요',
    install: '홈 화면에 설치한 앱에서 켤 수 있어요',
    server: '지금은 알림을 보낼 수 없어요',
  };

  let turning = $state(false);

  async function turn(on: boolean): Promise<void> {
    if (turning) return;
    if (!on) {
      await push.disable().catch(() => toast.show('알림을 끄지 못했어요'));
      return;
    }
    turning = true;
    const why = await push.enable();
    turning = false;
    toast.show(why === '' ? '이 기기로 알림을 보내 드려요' : why);
  }

  let theme = $state(currentTheme());
  let claude = $state<Claude | null>(null);
  let backup = $state.raw<Backup | 'failed' | null>(null);

  const claudeStatus = $derived.by(() => {
    if (claude === null) return { text: CHECKING };
    if (claude === 'ready') return { text: '연결됐어요' };
    if (claude === 'login') return { text: '다시 로그인이 필요해요', bad: true };
    return { text: FAILED, onretry: () => void loadClaude() };
  });
  const backupStatus = $derived.by(() => {
    if (backup === null) return { text: CHECKING };
    if (backup === 'failed') return { text: FAILED, onretry: () => void loadBackup() };
    if (backup.at !== null) return { text: dateLabel(backup.at) };
    return { text: backup.on ? '아직 백업하지 못했어요' : '백업하지 않아요' };
  });

  async function loadClaude(): Promise<void> {
    claude = null;
    claude = await api<{ state: Claude }>('/api/claude').then((r) => r.state, () => 'unreachable' as const);
  }

  async function loadBackup(): Promise<void> {
    backup = null;
    backup = await api<Backup>('/api/backup').catch(() => 'failed' as const);
  }

  async function leave(): Promise<void> {
    try {
      if (!(await logout())) toast.show('아직 저장하지 못한 글이 있어 로그아웃하지 않았어요');
    } catch (e) {
      toast.show(e instanceof ApiError ? e.message : '로그아웃하지 못했어요');
    }
  }

  onMount(() => {
    void loadClaude();
    void loadBackup();
  });
</script>

<h1 class="disp">설정</h1>
<SettingsView
  push={push.state === 'on' ? true : push.state === 'off' && !turning ? false : push.state === 'off' ? true : null}
  pushNote={NOTES[push.state] ?? ''}
  {theme}
  home={prefs.home}
  name={session.username}
  claude={claudeStatus}
  backup={backupStatus}
  onpush={(on) => void turn(on)}
  ontheme={(t) => applyTheme((theme = t))}
  onhome={(h) => prefs.setHome(h)}
  onlogout={() => void leave()}
/>
<UnusedFiles />

<style>
  h1 { font-size: var(--fs-title); margin: 10px 0 26px; }
  @media (max-width: 1023.98px) {
    h1 { margin: 4px 0 16px; }
  }
</style>
