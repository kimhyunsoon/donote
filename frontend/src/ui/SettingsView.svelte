<script lang="ts">
  import type { Theme } from '../lib/theme';
  import type { HomeView } from '../stores/prefs.svelte';
  import Button from './Button.svelte';
  import Segmented from './Segmented.svelte';
  import SettingRow from './SettingRow.svelte';
  import Toggle from './Toggle.svelte';

  interface Status {
    text: string;
    bad?: boolean;
    onretry?: () => void;
  }
  interface Props {
    /** 이 기기에서 알림을 켤 수 없으면 null */
    push: boolean | null;
    /** 켤 수 없는 까닭 */
    pushNote?: string;
    theme: Theme;
    home: HomeView;
    name: string;
    claude: Status;
    backup: Status;
    onpush: (on: boolean) => void;
    ontheme: (theme: Theme) => void;
    onhome: (home: HomeView) => void;
    onlogout: () => void;
  }
  let { push, pushNote = '', theme, home, name, claude, backup, onpush, ontheme, onhome, onlogout }: Props = $props();
</script>

{#snippet status(s: Status)}
  <span class="num" class:danger={s.bad} role="status">{s.text}</span>
  {#if s.onretry}<Button small onclick={s.onretry}>다시 확인</Button>{/if}
{/snippet}

<div class="frame">
  <SettingRow label="이 기기에서 알림 받기">{#if pushNote}<span class="note">{pushNote}</span>{/if}<Toggle label="이 기기에서 알림 받기" checked={push === true} disabled={push === null} onchange={onpush} /></SettingRow>
  <SettingRow label="화면">
    <Segmented label="화면" options={[{ value: 'light', label: '라이트' }, { value: 'dark', label: '다크' }]} value={theme} onchange={ontheme} />
  </SettingRow>
  <SettingRow label="홈">
    <Segmented label="홈" options={[{ value: 'open', label: '펼침' }, { value: 'preview', label: '미리보기' }]} value={home} onchange={onhome} />
  </SettingRow>
  <SettingRow label="이름">{name}</SettingRow>
  <SettingRow label="Claude 연결">{@render status(claude)}</SettingRow>
  <SettingRow label="마지막 백업">{@render status(backup)}</SettingRow>
  <button type="button" class="out" onclick={onlogout}>로그아웃</button>
</div>

<style>
  .frame { padding: 8px 20px; }
  .note { font-size: var(--fs-small); }
  .out { width: 100%; min-height: 54px; border-top: 1px solid var(--line); text-align: left; }
  @media (hover: hover) {
    .out:hover { text-decoration: underline; text-underline-offset: 4px; }
  }
  @media (max-width: 1023.98px) {
    .frame { padding: 8px 16px; }
  }
</style>
