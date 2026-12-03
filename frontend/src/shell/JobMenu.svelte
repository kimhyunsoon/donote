<script lang="ts" module>
  export type JobAction = 'follow' | 'retry' | 'revert' | 'remove';
</script>

<script lang="ts">
  import { tick } from 'svelte';
  import { retryable, type Job } from '../lib/job';
  import type { MenuItem } from '../lib/menu';
  import { claude } from '../stores/claude.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';

  interface Props {
    job: Job;
    /** 되돌리기를 따로 보이는 자리면 메뉴에 넣지 않는다 */
    revert?: boolean;
    onpick: (what: JobAction) => void;
  }
  let { job, revert = true, onpick }: Props = $props();

  let button: HTMLButtonElement | undefined = $state();
  let open = $state(false);

  const items = $derived<MenuItem[]>([
    ...(claude.blocked ? [] : [{ id: 'follow', label: '이어서 요청', icon: 'chats' as const }]),
    ...(!claude.blocked && retryable(job) ? [{ id: 'retry', label: '다시 하기', icon: 'arrow-clockwise' as const }] : []),
    ...(revert && job.status === 'done' && job.changed ? [{ id: 'revert', label: '되돌리기', icon: 'arrow-counter-clockwise' as const }] : []),
    { id: 'remove', label: '지우기', icon: 'trash', danger: true },
  ]);

  // 메뉴가 닫히며 초점을 이 버튼에 돌려준 뒤에 한다. 하는 일이 초점을 옮길 수 있다
  async function pick(what: string): Promise<void> {
    open = false;
    await tick();
    onpick(what as JobAction);
  }
</script>

<button type="button" class="more" aria-label="요청 메뉴" aria-haspopup="menu" aria-expanded={open} bind:this={button} onclick={() => (open = !open)}>
  <Icon name="dots-three" size={22} />
</button>

{#if open && button}
  <Popover label="요청 메뉴" anchor={button} width={200} align="end" onclose={() => (open = false)}>
    <Menu label="요청 메뉴" focus {items} onpick={(id) => void pick(id)} onclose={() => (open = false)} />
  </Popover>
{/if}

<style>
  .more { display: grid; place-items: center; width: var(--tap); height: var(--tap); border-radius: var(--r); color: var(--ink); flex-shrink: 0; transition: background-color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  .more:active { transform: scale(var(--press)); }
  .more[aria-expanded='true'] { background: var(--sel); }
  @media (hover: hover) {
    .more:hover { background: var(--sel); }
  }
</style>
