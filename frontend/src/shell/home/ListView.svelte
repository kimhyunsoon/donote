<script lang="ts">
  import { follow } from '../../lib/follow.svelte';
  import { hold, type Press } from '../../lib/hold';
  import { iconOf, titleOf, type PageNode } from '../../lib/page';
  import { library } from '../../stores/library.svelte';
  import { pageActions } from '../../stores/page-actions.svelte';
  import { href } from '../../stores/route.svelte';
  import Emoji from '../../ui/Emoji.svelte';
  import PageHold from './PageHold.svelte';

  function name(n: PageNode): string {
    return n.broken ? '열 수 없는 페이지' : titleOf(n);
  }

  let root: HTMLElement | undefined = $state();
  follow(() => root, 'data-node', () => library.tree);

  let held = $state.raw<Press<string> | null>(null);

  function heldAt(t: Element): { what: string; el: HTMLElement } | null {
    const a = t.closest<HTMLElement>('a[data-node]');
    const id = a?.dataset.node;
    if (!a || !id || pageActions.node(id)?.broken !== false) return null;
    return { what: id, el: a };
  }
</script>

<ul bind:this={root} use:hold={{ find: heldAt, onhold: (p) => (held = p) }}>
  {#each library.tree.nodes as n (n.id)}
    <li>
      <a class:has={n.children.length > 0} data-node={n.id} href={href({ name: 'page', id: n.id })}><Emoji of={iconOf(n)} size={24} /><span>{name(n)}</span></a>
      {#if n.children.length > 0}
        <ul class="in">
          {#each n.children as c (c.id)}
            <li><a data-node={c.id} href={href({ name: 'page', id: c.id })}><Emoji of={iconOf(c)} /><span>{name(c)}</span></a></li>
          {/each}
        </ul>
      {/if}
    </li>
  {/each}
</ul>

{#if held}
  {#key held}<PageHold press={held} onclose={() => (held = null)} />{/key}
{/if}

<style>
  a { display: flex; align-items: center; gap: 14px; min-height: 56px; font-size: 20px; }
  span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .has { font-weight: 600; }
  .in { padding-left: 38px; }
  .in a { gap: 12px; min-height: 44px; font-size: var(--fs); }
  /* 꾹 누르면 페이지 메뉴가 뜬다. 기기의 링크 메뉴와 글 고르기는 띄우지 않는다 */
  @media (hover: none) {
    a { -webkit-touch-callout: none; -webkit-user-select: none; user-select: none; }
  }
</style>
