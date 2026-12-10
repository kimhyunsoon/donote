<script lang="ts" module>
  import type { IconName } from '../icons';

  export type SettingsPart = 'account' | 'general' | 'notify' | 'link';

  /** 설정의 쪽. PC 설정 창의 왼쪽 목록과 모바일 시트의 묶음 제목 */
  export const SETTINGS_PARTS: { id: SettingsPart | 'files'; label: string; icon: IconName }[] = [
    { id: 'account', label: '계정', icon: 'user-circle' },
    { id: 'general', label: '일반', icon: 'gear' },
    { id: 'notify', label: '알림', icon: 'bell' },
    { id: 'link', label: '연결', icon: 'plugs' },
    { id: 'files', label: '파일', icon: 'file' },
  ];
</script>

<script lang="ts">
  import type { Theme } from '../lib/theme';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import NameField from './NameField.svelte';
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
    /** 켤 수 없는 까닭이나 받는 방법 */
    pushNote?: string;
    /** 데스크톱 앱의 로그인 시 실행. 없으면 줄을 보이지 않는다 */
    autostart?: boolean;
    /** 받을 수 있는 데스크톱 앱의 판. 없으면 줄을 보이지 않는다 */
    installer?: string;
    theme: Theme;
    name: string;
    /** 이 쪽만 보인다. 없으면 모두 */
    only?: SettingsPart;
    /** 모두 보일 때 쪽마다 제목을 단다 */
    grouped?: boolean;
    claude: Status;
    backup: Status;
    onpush: (on: boolean) => void;
    onautostart?: (on: boolean) => void;
    oninstall?: () => void;
    ontheme: (theme: Theme) => void;
    onlogout: () => void;
    /** 이름을 바꾼다. 거절되면 그 까닭, 되면 빈 글 */
    onrename: (name: string) => Promise<string>;
  }
  let { push, pushNote = '', autostart, onautostart, installer, oninstall, theme, name, only, grouped = false, claude, backup, onpush, ontheme, onlogout, onrename }: Props = $props();

  const show = (part: SettingsPart): boolean => only === undefined || only === part;
</script>

{#snippet status(s: Status)}
  <span class="num" class:danger={s.bad} role="status">{s.text}</span>
  {#if s.onretry}<Button small onclick={s.onretry}>다시 확인</Button>{/if}
{/snippet}

{#snippet head(part: SettingsPart)}
  {#if grouped && only === undefined}
    {@const p = SETTINGS_PARTS.find((x) => x.id === part)}
    {#if p}<h3 class="group"><Icon name={p.icon} size={17} />{p.label}</h3>{/if}
  {/if}
{/snippet}

<div class="frame" class:grouped>
  {#if show('account')}
    {@render head('account')}
    <SettingRow label="이름"><NameField {name} onsave={onrename} /></SettingRow>
  {/if}
  {#if show('account') && grouped}
    <div class="out"><Button small onclick={onlogout}>로그아웃</Button></div>
  {/if}
  {#if show('general')}
    {@render head('general')}
    <SettingRow label="화면">
      <Segmented round label="화면" options={[{ value: 'light', label: '라이트' }, { value: 'dark', label: '다크' }]} value={theme} onchange={ontheme} />
    </SettingRow>
    {#if autostart !== undefined}
      <SettingRow label="로그인 시 실행"><Toggle label="로그인 시 실행" checked={autostart} onchange={(on) => onautostart?.(on)} /></SettingRow>
    {/if}
    {#if installer !== undefined}
      <SettingRow label="데스크톱 앱"><span class="num">{installer}</span><Button small icon="download-simple" onclick={oninstall}>윈도우용 받기</Button></SettingRow>
      <p class="hint">설치할 때 Windows의 PC 보호 창이 뜨면 추가 정보를 누르고 실행을 눌러요.</p>
    {/if}
  {/if}
  {#if show('notify')}
    {@render head('notify')}
    <SettingRow label="이 기기에서 알림 받기">{#if pushNote}<span class="note">{pushNote}</span>{/if}<Toggle label="이 기기에서 알림 받기" checked={push === true} disabled={push === null} onchange={onpush} /></SettingRow>
  {/if}
  {#if show('link')}
    {@render head('link')}
    <SettingRow label="Claude 연결">{@render status(claude)}</SettingRow>
    <SettingRow label="마지막 백업">{@render status(backup)}</SettingRow>
  {/if}
  {#if show('account') && !grouped}
    <div class="out"><Button small onclick={onlogout}>로그아웃</Button></div>
  {/if}
</div>

<style>
  .frame { padding: 8px 20px; }
  .note { font-size: var(--fs-small); }
  .hint { margin: -4px 0 0; padding-bottom: 12px; color: var(--sub); font-size: var(--fs-small); text-align: right; }
  .hint + :global(.row) { border-top: 1px solid var(--line); }
  .out { display: flex; justify-content: flex-end; padding: 12px 0 4px; }
  .group { display: flex; align-items: center; gap: 8px; padding: 20px 0 2px; color: var(--sub); font-size: var(--fs-small); font-weight: 600; }
  .frame.grouped { padding: 0; border: 0; }
  .grouped > .group:first-child { padding-top: 6px; }
  @media (max-width: 1023.98px) {
    .frame { padding: 8px 16px; }
  }
</style>
