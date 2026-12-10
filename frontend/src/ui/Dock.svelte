<script lang="ts" module>
  import type { IconName } from '../icons';

  export type DockId = 'tree' | 'new' | 'search' | 'ai' | 'notices';

  const LOOKS: Record<DockId, { label: string; icon: IconName }> = {
    tree: { label: '페이지와 설정', icon: 'sidebar-simple' },
    new: { label: '새 페이지', icon: 'note-pencil' },
    search: { label: '찾기', icon: 'magnifying-glass' },
    ai: { label: 'AI', icon: 'sparkle' },
    notices: { label: '알림', icon: 'bell' },
  };
</script>

<script lang="ts">
  import Avatar from './Avatar.svelte';
  import { emojiOf } from '../icons/emoji';
  import Icon from './Icon.svelte';

  interface Props {
    items: readonly DockId[];
    active: DockId | null;
    /** 읽지 않은 알림 */
    unread: number;
    /** AI 를 쓸 수 없다 */
    alert?: boolean;
    /** 이 기기에서 알림을 꺼 두었다 */
    muted?: boolean;
    /** 내 프로필 이모지. 있으면 페이지와 설정 단추에 아이콘 대신 보인다 */
    profile?: string | null;
    onpick: (id: DockId) => void;
  }
  let { items, active, unread, alert = false, muted = false, profile = null, onpick }: Props = $props();

  const badge = $derived(unread > 99 ? '99+' : String(unread));
</script>

<nav aria-label="바로 가기">
  {#each items as id (id)}
    {@const look = LOOKS[id]}
    <button
      type="button"
      data-dock={id}
      class:on={id === active}
      aria-pressed={id === 'new' ? undefined : id === active}
      aria-label={id === 'notices' && unread > 0 ? `${look.label}, 읽지 않은 것 ${unread}개` : id === 'notices' && muted ? `${look.label}, 이 기기에서 받지 않음` : id === 'ai' && alert ? `${look.label}, 지금은 쓸 수 없음` : look.label}
      title={look.label}
      onclick={() => onpick(id)}
    >
      {#if id === 'tree' && emojiOf(profile)}<Avatar emoji={profile} size={30} />{:else}<Icon name={look.icon} size={24} />{/if}
      {#if id === 'notices' && unread > 0}<span class="badge num" aria-hidden="true">{badge}</span>
      {:else if id === 'notices' && muted}<span class="badge dot" aria-hidden="true"></span>
      {:else if id === 'ai' && alert}<span class="badge alert" aria-hidden="true">!</span>{/if}
    </button>
  {/each}
</nav>

<style>
  nav { display: inline-flex; align-items: center; gap: 4px; padding: 6px; border: 1px solid var(--line); border-radius: 30px; background: var(--raise); box-shadow: var(--shadow); }
  button { position: relative; display: grid; place-items: center; width: 48px; height: 44px; border-radius: 22px; color: var(--ink); transition: background-color var(--t) var(--ease), color var(--t) var(--ease), transform var(--t-fast) var(--ease); }
  button:active { transform: scale(var(--press)); }
  .on { background: var(--acc); color: var(--on); }
  .badge { position: absolute; top: 3px; right: 4px; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--danger); color: var(--ond); font-size: 11px; font-weight: 700; line-height: 18px; text-align: center; box-shadow: 0 0 0 2px var(--raise); animation: pop var(--t) var(--ease); }
  .alert { min-width: 18px; padding: 0; }
  .dot { top: 7px; right: 11px; min-width: 10px; width: 10px; height: 10px; padding: 0; }
  .on .badge { box-shadow: 0 0 0 2px var(--acc); }
  @keyframes pop { from { opacity: 0; transform: scale(0.6); } }
  @media (hover: hover) {
    button:hover:not(.on) { background: var(--sel); }
  }
</style>
