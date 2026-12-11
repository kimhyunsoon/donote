<script lang="ts">
  import PagePicker from '../edit/PagePicker.svelte';
  import { titleOf, type PageName } from '../lib/page';
  import { library } from '../stores/library.svelte';
  import { pageActions } from '../stores/page-actions.svelte';
  import { prefs } from '../stores/prefs.svelte';
  import { router } from '../stores/route.svelte';
  import { toast } from '../stores/toast.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import { copyPath } from './crumbs';
  import ShareBox from './ShareBox.svelte';

  /** 이 페이지의 메뉴. wide 가 false 면 넓게 보기를 내지 않는다. float 면 떠 있는 둥근 버튼이다 */
  let { id, wide = true, float = false }: { id: string; wide?: boolean; float?: boolean } = $props();

  let button: HTMLButtonElement | undefined = $state();
  let open = $state<'menu' | 'move' | 'share' | null>(null);

  const isWide = $derived(prefs.wide.has(id));
  const items = $derived([
    ...(wide ? [{ id: 'wide', label: '넓게 보기', icon: isWide ? ('arrows-in-line-horizontal' as const) : ('arrows-out-line-horizontal' as const), checked: isWide }] : []),
    { id: 'move', label: '다른 페이지로 옮기기', icon: 'arrow-bend-up-right' as const },
    { id: 'share', label: '공유', icon: 'link' as const },
    { id: 'path', label: '경로 복사', icon: 'copy' as const },
    { id: 'remove', label: '페이지 지우기', icon: 'trash' as const, danger: true },
  ]);

  function pick(what: string): void {
    if (what === 'wide') {
      prefs.setWide(id, !isWide);
      open = null;
    } else if (what === 'move') open = 'move';
    else if (what === 'share') open = 'share';
    else if (what === 'path') {
      open = null;
      void copyPath(id);
    }
    else {
      open = null;
      void pageActions.remove(id);
    }
  }

  async function move(to: PageName | null): Promise<void> {
    open = null;
    if (!(await pageActions.move(id, to?.id ?? null))) return;
    const where = to ? titleOf(to) : '맨 위';
    toast.show(`${where} 로 옮겼어요.`, 5000, to ? { label: '열기', run: () => router.go({ name: 'page', id: to.id }) } : undefined);
  }

  // 자기와 안쪽 페이지, 지금의 부모는 고르지 않는다
  const parent = $derived(library.trail(id).at(-2)?.id);
</script>

<button type="button" class="more" class:round={float} aria-label="페이지 메뉴" aria-haspopup="menu" aria-expanded={open !== null} bind:this={button} onclick={() => (open = open ? null : 'menu')}>
  <Icon name="dots-three" size={26} />
</button>

{#if open === 'menu' && button}
  <Popover label="페이지 메뉴" anchor={button} width={240} onclose={() => (open = null)}>
    <Menu label="페이지 메뉴" focus {items} onpick={pick} onclose={() => (open = null)} />
  </Popover>
{:else if open === 'share' && button}
  <Popover label="공유" anchor={button} width={340} align="end" onclose={() => (open = null)}>
    <ShareBox {id} />
  </Popover>
{:else if open === 'move' && button}
  <PagePicker label="옮길 곳" anchor={button} without={[id]} except={parent} onpick={(p) => void move(p)} ontop={parent === undefined ? undefined : () => void move(null)} onclose={() => (open = null)} />
{/if}

<style>
  .more { display: grid; place-items: center; width: var(--tap); height: var(--tap); border-radius: var(--r); color: var(--ink); flex-shrink: 0; transition: background-color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  .more:active { transform: scale(var(--press)); }
  .more[aria-expanded='true'] { background: var(--sel); }
  .round { width: 44px; height: 44px; border: 1px solid var(--line); border-radius: 50%; background: var(--raise); box-shadow: var(--shadow); }
  @media (hover: hover) {
    .more:hover { background: var(--sel); }
  }
</style>
