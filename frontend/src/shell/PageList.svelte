<script lang="ts">
  import { iconOf, titleOf, type PageNode } from '../lib/page';
  import { library } from '../stores/library.svelte';
  import { href } from '../stores/route.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';

  let { nodes }: { nodes: readonly PageNode[] } = $props();
</script>

{#if library.state === 'error'}
  <div class="note">
    <p>{library.error}</p>
    <Button onclick={() => void library.load()}>다시 시도</Button>
  </div>
{:else if library.state === 'ready' && nodes.length === 0}
  <p class="note">아직 페이지가 없어요</p>
{:else}
  <ul>
    {#each nodes as n (n.id)}
      <li>
        <a href={href({ name: 'page', id: n.id })}>
          <Icon name={iconOf(n)} size={26} /><span>{n.broken ? '열 수 없는 페이지' : titleOf(n)}</span>
        </a>
      </li>
    {/each}
  </ul>
{/if}

<style>
  a { display: flex; align-items: center; gap: 16px; min-height: 64px; margin: 0 -16px; padding: 0 16px; border-radius: 14px; font-size: 22px; }
  @media (hover: hover) {
    a:hover { background: var(--sel); }
  }
  span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 20vh; color: var(--sub); }
  @media (max-width: 1023.98px) {
    a { min-height: 56px; gap: 14px; font-size: 20px; }
  }
</style>
