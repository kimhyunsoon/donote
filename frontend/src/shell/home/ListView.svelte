<script lang="ts">
  import { follow } from '../../lib/follow.svelte';
  import { iconOf, titleOf, type PageNode } from '../../lib/page';
  import { library } from '../../stores/library.svelte';
  import { href } from '../../stores/route.svelte';
  import Emoji from '../../ui/Emoji.svelte';

  function name(n: PageNode): string {
    return n.broken ? '열 수 없는 페이지' : titleOf(n);
  }

  let root: HTMLElement | undefined = $state();
  follow(() => root, 'data-node', () => library.tree);
</script>

<ul bind:this={root}>
  {#each library.tree.nodes as n (n.id)}
    <li data-node={n.id}>
      <a class:has={n.children.length > 0} href={href({ name: 'page', id: n.id })}><Emoji of={iconOf(n)} size={24} /><span>{name(n)}</span></a>
      {#if n.children.length > 0}
        <ul class="in">
          {#each n.children as c (c.id)}
            <li data-node={c.id}><a href={href({ name: 'page', id: c.id })}><Emoji of={iconOf(c)} /><span>{name(c)}</span></a></li>
          {/each}
        </ul>
      {/if}
    </li>
  {/each}
</ul>

<style>
  a { display: flex; align-items: center; gap: 14px; min-height: 56px; font-size: 20px; }
  span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .has { font-weight: 600; }
  .in { padding-left: 38px; }
  .in a { gap: 12px; min-height: 44px; font-size: var(--fs); }
</style>
