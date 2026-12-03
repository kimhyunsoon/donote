<script lang="ts">
  import { iconOf, titleOf, type PageName } from '../lib/page';
  import { sharing } from '../lib/share';
  import { href } from '../stores/route.svelte';
  import Emoji from '../ui/Emoji.svelte';

  interface Props {
    page: PageName | undefined;
    /** 글 사이에 놓는 크기 */
    inline?: boolean;
  }
  let { page, inline = false }: Props = $props();
</script>

{#if page && sharing()}
  <span class="plain" class:inline><Emoji of={iconOf(page)} size={inline ? 16 : 20} /><span class="name">{titleOf(page)}</span></span>
{:else if page}
  <a class:inline href={href({ name: 'page', id: page.id })}><Emoji of={iconOf(page)} size={inline ? 16 : 20} /><span class="pageref">{titleOf(page)}</span></a>
{:else}
  <span class="sub">없는 페이지</span>
{/if}

<style>
  a, .plain { display: inline-flex; align-items: center; gap: 10px; max-width: 100%; }
  .name { min-width: 0; overflow-wrap: anywhere; }
  .pageref { min-width: 0; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; transition: border-color var(--t-fast) var(--ease); }
  .inline { gap: 5px; padding: 0 2px; vertical-align: bottom; }
  @media (hover: hover) {
    a:hover .pageref { border-color: var(--ink); }
  }
  @media (pointer: coarse), (max-width: 1023.98px) {
    a:not(.inline), .plain:not(.inline) { min-height: 34px; }
  }
</style>
