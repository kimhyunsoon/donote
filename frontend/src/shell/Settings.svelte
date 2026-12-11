<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { logout } from '../lib/auth';
  import { dateLabel } from '../lib/dates';
  import { desktop, desktopMain, desktopUpdates, downloadInstaller, installerVersion } from '../lib/desktop';
  import { applyTheme, currentTheme } from '../lib/theme';
  import { claude } from '../stores/claude.svelte';
  import { confirm } from '../stores/confirm.svelte';
  import { push } from '../stores/push.svelte';
  import { session } from '../stores/session.svelte';
  import { toast } from '../stores/toast.svelte';
  import { users } from '../stores/users.svelte';
  import Icon from '../ui/Icon.svelte';
  import SettingsView, { SETTINGS_PARTS, type SettingsPart } from '../ui/SettingsView.svelte';
  import McpKeys from './McpKeys.svelte';
  import UnusedFiles from './UnusedFiles.svelte';

  /** 이 쪽만 보인다. 없으면 모두. grouped 면 쪽마다 제목을 단다 */
  let { only, grouped = false }: { only?: SettingsPart | 'files'; grouped?: boolean } = $props();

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
    server: '지금은 알림을 보낼 수 없어요',
  };

  /** 데스크톱 앱의 로그인 시 실행. 브라우저이거나 앱이 답하지 않으면 undefined */
  let autostart = $state<boolean | undefined>(undefined);
  /** 받을 수 있는 데스크톱 앱의 버전. 받을 수 없으면 undefined */
  let installer = $state<string | undefined>(undefined);
  /** 데스크톱 앱 안에서 지금 앱의 버전. 브라우저이거나 업데이트 확인이 없는 옛 앱이면 undefined */
  let appVersion = $state<string | undefined>(undefined);

  async function setAutostart(on: boolean): Promise<void> {
    autostart = on;
    const now = await desktop.setAutostart(on);
    autostart = now ?? !on;
    if (now !== on) toast.show('로그인 시 실행을 바꾸지 못했어요.');
  }

  async function turn(on: boolean): Promise<void> {
    if (push.state === 'desktop') return push.setDesktop(on);
    if (push.turning) return;
    if (!on) {
      await push.disable().catch(() => toast.show('알림을 끄지 못했어요.'));
      return;
    }
    await push.unmute();
  }

  let theme = $state(currentTheme());
  let backup = $state.raw<Backup | 'failed' | null>(null);

  const claudeStatus = $derived.by(() => {
    const retry = () => void claude.check();
    if (claude.state === null) return claude.failed ? { text: FAILED, onretry: retry } : { text: CHECKING };
    if (claude.state === 'ready') return { text: '연결됐어요' };
    if (claude.state === 'off') return { text: '요청을 처리하지 못해요' };
    if (claude.state === 'login') return { text: '다시 로그인이 필요해요', bad: true };
    return { text: '지금은 연결할 수 없어요', bad: true, onretry: retry };
  });
  const backupStatus = $derived.by(() => {
    if (backup === null) return { text: CHECKING };
    if (backup === 'failed') return { text: FAILED, onretry: () => void loadBackup() };
    if (backup.at !== null) return { text: dateLabel(backup.at) };
    return { text: backup.on ? '아직 백업하지 못했어요' : '백업하지 않아요' };
  });

  async function loadBackup(): Promise<void> {
    backup = null;
    backup = await api<Backup>('/api/backup').catch(() => 'failed' as const);
  }

  async function setEmoji(emoji: string | null): Promise<void> {
    try {
      await users.setEmoji(emoji);
    } catch (e) {
      toast.show(e instanceof ApiError && e.status === 0 ? e.message : '프로필을 바꾸지 못했어요.');
    }
  }

  async function rename(name: string): Promise<string> {
    const got = await users.rename(name);
    if ('error' in got) return got.error;
    session.name = got.name;
    void users.load();
    return '';
  }

  async function leave(): Promise<void> {
    if (!(await confirm.ask({ title: '로그아웃할까요?', action: '로그아웃' }))) return;
    try {
      if (!(await logout())) toast.show('아직 저장하지 못한 글이 있어 로그아웃하지 않았어요.');
    } catch (e) {
      toast.show(e instanceof ApiError ? e.message : '로그아웃하지 못했어요.');
    }
  }

  onMount(() => {
    void claude.check();
    void loadBackup();
    if (desktopMain()) {
      void desktop.autostart().then((on) => (autostart = on));
      void desktop.version().then((v) => (appVersion = v));
    }
    void installerVersion().then((v) => (installer = v));
  });
</script>

{#if only !== 'files'}
  <SettingsView
    push={push.state === 'desktop' ? push.desktopOn : push.state === 'on' ? true : push.state === 'off' ? push.turning : null}
    pushNote={NOTES[push.state] ?? ''}
    {autostart}
    onautostart={(on) => void setAutostart(on)}
    {installer}
    oninstall={downloadInstaller}
    {appVersion}
    onupdate={desktopUpdates() ? () => void desktop.checkUpdate() : undefined}
    {theme}
    name={session.name}
    emoji={session.emoji}
    onemoji={(e) => void setEmoji(e)}
    {only}
    {grouped}
    claude={claudeStatus}
    backup={backupStatus}
    onpush={(on) => void turn(on)}
    ontheme={(t) => applyTheme((theme = t))}
    onlogout={() => void leave()}
    onrename={rename}
  />
{/if}
{#if only === undefined || only === 'link'}
  <McpKeys />
{/if}
{#if only === undefined || only === 'files'}
  {#if grouped && only === undefined}
    {@const p = SETTINGS_PARTS.find((x) => x.id === 'files')}
    {#if p}<h3 class="group"><Icon name={p.icon} size={17} />{p.label}</h3>{/if}
  {/if}
  <UnusedFiles first={only === 'files' || grouped} title={!grouped} />
{/if}

<style>
  .group { display: flex; align-items: center; gap: 8px; padding: 20px 0 2px; color: var(--sub); font-size: var(--fs-small); font-weight: 600; }
</style>
