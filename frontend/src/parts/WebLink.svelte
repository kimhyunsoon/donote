<script lang="ts">
  import type { Snippet } from 'svelte';

  let { url, children }: { url: string; children: Snippet } = $props();
</script>

<a href={url} target="_blank" rel="noopener noreferrer">{@render children()}</a>

<style>
  a { text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--text-sub); overflow-wrap: anywhere; }
</style>
