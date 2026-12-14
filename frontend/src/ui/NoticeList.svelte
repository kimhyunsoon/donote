<script lang="ts" module>
  export interface PageNotice {
    id: number;
    type: 'mention' | 'remind' | 'pensieve';
    /** 부른 사람. 리마인더에는 없다 */
    by: string | null;
    title: string;
    text: string;
    at: string;
    read: boolean;
  }

</script>

<script lang="ts" generics="T extends PageNotice">
  import { dateLabel } from '../lib/dates';
  import { follow } from '../lib/follow.svelte';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';
  import Toggle from './Toggle.svelte';

  interface Props {
    notices: readonly T[];
    /** 이미 제목이 있는 곳에 놓이면 뺀다 */
    titled?: boolean;
    onopen: (notice: T) => void;
    onreadall: () => void;
    /** 이 기기에서 알림을 꺼 두었다 */
    muted?: boolean;
    onunmute?: () => void;
    /** 읽지 않은 것만 보인다 */
    unreadOnly?: boolean;
    onunreadonly?: (on: boolean) => void;
  }
  let { notices, titled = true, onopen, onreadall, muted = false, onunmute, unreadOnly = false, onunreadonly }: Props = $props();

  const unread = $derived(notices.filter((n) => !n.read).length);
  const shown = $derived(unreadOnly ? notices.filter((n) => !n.read) : notices);
  let root: HTMLElement | undefined = $state();
  // 알림 창은 아래에 붙어 위로 자란다
  follow(() => root, 'data-notice', () => shown, { screen: true });

  function onkeydown(e: KeyboardEvent): void {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) return;
    const all = [...(root?.querySelectorAll('button') ?? [])];
    e.preventDefault();
    all[Math.max(0, Math.min(all.length - 1, all.indexOf(document.activeElement as HTMLButtonElement) + step))]?.focus();
  }
</script>

{#if titled || unread > 0 || (onunreadonly && notices.length > 0)}
  <div class="head">
    {#if titled}<h2 class="disp">알림</h2>{/if}
    <span class="grow"></span>
    {#if unread > 0}<Button small variant="ghost" onclick={onreadall}>모두 읽음</Button>{/if}
    {#if onunreadonly && notices.length > 0}
      <label class="only">읽지 않음만<Toggle checked={unreadOnly} label="읽지 않음만" onchange={onunreadonly} /></label>
    {/if}
  </div>
{/if}
{#if muted && onunmute}
  <div class="muted">
    <span class="bell"><Icon name="bell" /><span class="badge" aria-hidden="true"></span></span>
    <span class="say">이 기기에서 알림을 받지 않고 있어요.</span>
    <Button small onclick={onunmute}>켜기</Button>
  </div>
{/if}
{#if notices.length === 0}
  <p class="empty">아직 알림이 없어요.</p>
{:else if shown.length === 0}
  <p class="empty">읽지 않은 알림이 없어요.</p>
{:else}
  <div class="list" role="presentation" bind:this={root} {onkeydown}>
    {#each shown as n (n.id)}
      <button type="button" class:unread={!n.read} data-notice={n.id} onclick={() => onopen(n)}>
        <Icon name={n.type === 'mention' ? 'at' : n.type === 'pensieve' ? 'brain' : 'bell-ringing'} />
        <span class="body">
          <span class="text">{n.text || (n.type === 'remind' ? '리마인더' : n.type === 'pensieve' ? n.title : '멘션')}</span>
          <span class="meta num">{n.by ? `${n.by}, ` : ''}{n.title || '제목 없음'}<span class="when">{dateLabel(n.at)}</span></span>
        </span>
        <span class="dot" class:gone={n.read} role="img" aria-label={n.read ? '읽음' : '읽지 않음'}></span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .head { display: flex; align-items: center; min-height: var(--tap); padding-left: 10px; }
  h2 { font-size: 17px; }
  .list button { transition: background var(--t-fast) var(--ease); }
  .dot { transition: opacity var(--t) var(--ease); }
  button { width: 100%; display: flex; gap: 12px; padding: 10px; border-radius: var(--r); text-align: left; }
  button:focus-visible { outline-offset: -2px; }
  @media (hover: hover) {
    .list button:hover { background: var(--sel); }
  }
  .list button > :global(.ic) { margin-top: 2px; }
  .body { flex: 1; min-width: 0; }
  .text { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; overflow-wrap: anywhere; font-size: var(--fs-menu); color: var(--sub); }
  .unread .text { color: var(--ink); font-weight: 500; }
  .meta { display: block; font-size: var(--fs-small); color: var(--sub); }
  .when { margin-left: 8px; white-space: nowrap; }
  .dot { width: 8px; height: 8px; margin-top: 8px; border-radius: 50%; background: var(--acc); flex-shrink: 0; }
  .gone { opacity: 0; }
  .muted { display: flex; align-items: center; gap: 10px; margin: 2px 0 8px; padding: 8px 8px 8px 12px; border-radius: var(--r); background: var(--sel); font-size: var(--fs-menu); }
  .say { flex: 1; min-width: 0; }
  .bell { position: relative; display: inline-flex; }
  .badge { position: absolute; top: -2px; right: -3px; width: 8px; height: 8px; border-radius: 50%; background: var(--danger); box-shadow: 0 0 0 2px var(--sel); }
  .only { display: inline-flex; align-items: center; gap: 8px; margin: 0 8px 0 6px; font-size: var(--fs-small); color: var(--sub); cursor: pointer; user-select: none; }
  .empty { padding: 28px 10px 32px; text-align: center; color: var(--sub); }
</style>
