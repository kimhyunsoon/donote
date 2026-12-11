<script lang="ts">
  import { pensieve } from '../stores/pensieve.svelte';
  import { href } from '../stores/route.svelte';
  import Icon from '../ui/Icon.svelte';

  let { id }: { id: string } = $props();
  const memory = $derived(pensieve.nameOf(id));
</script>

{#if memory}
  <a class="mem" href={href({ name: 'memory', id })}><Icon name="brain" size={16} /><span class="pageref">{memory.title}</span></a>
{:else}
  <span class="sub">없는 기억</span>
{/if}

<style>
  .mem { display: inline-flex; align-items: center; gap: 4px; max-width: 100%; padding: 0 2px; vertical-align: bottom; }
  .pageref { min-width: 0; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; transition: border-color var(--t-fast) var(--ease); }
  @media (hover: hover) {
    .mem:hover .pageref { border-color: var(--ink); }
  }
</style>
