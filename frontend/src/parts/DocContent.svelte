<script lang="ts">
  import type { TreeNode } from '../lib/tree';
  import { library } from '../stores/library.svelte';

  let { node }: { node: TreeNode | null } = $props();
</script>

{#if node}
  <h1>{node.type === 'folder' ? node.name : node.title}</h1>
{:else if library.state === 'ready'}
  <p class="sub">문서를 찾을 수 없어요</p>
{/if}

<style>
  h1 { font-size: 1.9rem; line-height: 1.25; font-weight: 700; }
</style>
