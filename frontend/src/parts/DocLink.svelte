<script lang="ts">
  import type { Snippet } from 'svelte';
  import { labelOf } from '../lib/tree';
  import { library } from '../stores/library.svelte';
  import { href } from '../stores/route.svelte';

  let { path, children }: { path: string; children?: Snippet } = $props();

  const node = $derived(library.find(path));
</script>

{#if node?.type === 'doc'}
  <a href={href({ name: 'doc', path })}>{#if children}{@render children()}{:else}{labelOf(node)}{/if}</a>
{:else}
  <span class="missing">{#if children}{@render children()}{:else}없는 문서{/if}</span>
{/if}

<style>
  a { text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--text-sub); }
  .missing { color: var(--text-sub); }
</style>
