<script lang="ts" module>
  export type SettingsPart = 'account' | 'screen' | 'notify' | 'link';
</script>

<script lang="ts">
  import type { Theme } from '../lib/theme';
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
    name: string;
    /** 이 쪽만 보인다. 없으면 모두 */
    only?: SettingsPart;
    claude: Status;
    backup: Status;
    onpush: (on: boolean) => void;
    ontheme: (theme: Theme) => void;
    onlogout: () => void;
  }
  let { push, pushNote = '', theme, name, only, claude, backup, onpush, ontheme, onlogout }: Props = $props();

  const show = (part: SettingsPart): boolean => only === undefined || only === part;
</script>

{#snippet status(s: Status)}
  <span class="num" class:danger={s.bad} role="status">{s.text}</span>
  {#if s.onretry}<Button small onclick={s.onretry}>다시 확인</Button>{/if}
{/snippet}

<div class="frame">
  {#if show('account')}
    <SettingRow label="이름">{name}</SettingRow>
  {/if}
  {#if show('screen')}
    <SettingRow label="화면">
      <Segmented label="화면" options={[{ value: 'light', label: '라이트' }, { value: 'dark', label: '다크' }]} value={theme} onchange={ontheme} />
    </SettingRow>
  {/if}
  {#if show('notify')}
    <SettingRow label="이 기기에서 알림 받기">{#if pushNote}<span class="note">{pushNote}</span>{/if}<Toggle label="이 기기에서 알림 받기" checked={push === true} disabled={push === null} onchange={onpush} /></SettingRow>
  {/if}
  {#if show('link')}
    <SettingRow label="Claude 연결">{@render status(claude)}</SettingRow>
    <SettingRow label="마지막 백업">{@render status(backup)}</SettingRow>
  {/if}
  {#if show('account')}
    <button type="button" class="out" onclick={onlogout}>로그아웃</button>
  {/if}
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
