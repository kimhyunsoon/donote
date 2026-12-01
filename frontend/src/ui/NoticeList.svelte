<script lang="ts" module>
  export interface PageNotice {
    id: number;
    type: 'mention' | 'remind';
    /** 부른 사람. 리마인더에는 없다 */
    by?: string;
    page: string;
    text: string;
    at: string;
    read: boolean;
  }
</script>

<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import Button from './Button.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    notices: readonly PageNotice[];
    /** 이미 제목이 있는 곳에 놓이면 뺀다 */
    titled?: boolean;
    onopen: (notice: PageNotice) => void;
    onreadall: () => void;
  }
  let { notices, titled = true, onopen, onreadall }: Props = $props();

  const unread = $derived(notices.filter((n) => !n.read).length);
  let root: HTMLElement | undefined = $state();

  function onkeydown(e: KeyboardEvent): void {
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    if (step === 0) return;
    const all = [...(root?.querySelectorAll('button') ?? [])];
    e.preventDefault();
    all[Math.max(0, Math.min(all.length - 1, all.indexOf(document.activeElement as HTMLButtonElement) + step))]?.focus();
  }
</script>

{#if titled || unread > 0}
  <div class="head">
    {#if titled}<h2 class="disp">알림</h2>{/if}
    <span class="grow"></span>
    {#if unread > 0}<Button small variant="ghost" onclick={onreadall}>모두 읽음</Button>{/if}
  </div>
{/if}
{#if notices.length === 0}
  <p class="empty">아직 알림이 없어요</p>
{:else}
  <div class="list" role="presentation" bind:this={root} {onkeydown}>
    {#each notices as n (n.id)}
      <button type="button" class:unread={!n.read} onclick={() => onopen(n)}>
        <Icon name={n.type === 'mention' ? 'at' : 'bell-ringing'} />
        <span class="body">
          <span class="text">{n.text}</span>
          <span class="meta num">{n.by ? `${n.by}, ` : ''}{n.page}<span class="when">{dateLabel(n.at)}</span></span>
        </span>
        {#if !n.read}<span class="dot" role="img" aria-label="읽지 않음"></span>{/if}
      </button>
    {/each}
  </div>
{/if}

<style>
  .head { display: flex; align-items: center; min-height: var(--tap); padding-left: 10px; }
  h2 { font-size: 17px; }
  button { width: 100%; display: flex; gap: 12px; padding: 10px; border-radius: var(--r); text-align: left; }
  button:focus-visible { outline-offset: -2px; }
  @media (hover: hover) {
    .list button:hover { background: var(--sel); }
  }
  .list button > :global(.ic) { margin-top: 2px; }
  .body { flex: 1; min-width: 0; }
  .text { display: block; font-size: var(--fs-menu); color: var(--sub); }
  .unread .text { color: var(--ink); font-weight: 500; }
  .meta { display: block; font-size: var(--fs-small); color: var(--sub); }
  .when { margin-left: 8px; white-space: nowrap; }
  .dot { width: 8px; height: 8px; margin-top: 8px; border-radius: 50%; background: var(--acc); flex-shrink: 0; }
  .empty { padding: 28px 10px 32px; text-align: center; color: var(--sub); }
</style>
