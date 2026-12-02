<script lang="ts" module>
  export type DockId = 'home' | 'search' | 'new' | 'ai' | 'notices' | 'settings';
</script>

<script lang="ts">
  interface Props {
    active: DockId | null;
    /** 읽지 않은 알림 */
    unread: number;
    /** 아직 누를 수 없는 것 */
    off?: readonly DockId[];
    onpick: (id: DockId) => void;
  }
  let { active, unread, off = [], onpick }: Props = $props();

  const items = $derived<{ id: DockId; label: string }[]>([
    { id: 'home', label: '홈' },
    { id: 'search', label: '찾기' },
    { id: 'new', label: '새 페이지' },
    { id: 'ai', label: 'AI' },
    { id: 'notices', label: unread > 0 ? `알림 ${unread}` : '알림' },
    { id: 'settings', label: '설정' },
  ]);
</script>

<nav aria-label="바로 가기">
  {#each items as i (i.id)}
    <button type="button" data-dock={i.id} class:on={i.id === active} aria-current={i.id === active ? 'true' : undefined} disabled={off.includes(i.id)} onclick={() => onpick(i.id)}>{i.label}</button>
  {/each}
</nav>

<style>
  nav { display: inline-flex; align-items: center; gap: 6px; padding: 7px; border: 1px solid var(--line); border-radius: 30px; background: var(--raise); box-shadow: var(--shadow); }
  button { min-height: 40px; padding: 0 16px; border-radius: 24px; font-weight: 500; white-space: nowrap; transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  button:active:enabled { transform: scale(var(--press)); }
  .on { background: var(--acc); color: var(--on); font-weight: 600; }
  button:disabled { color: var(--sub); opacity: 0.6; }
  @media (hover: hover) {
    button:hover:enabled:not(.on) { background: var(--sel); }
  }
</style>
