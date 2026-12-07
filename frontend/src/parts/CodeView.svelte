<script lang="ts">
  import { highlight } from '../lib/code.svelte';
  import { textOf } from '../lib/pieces';
  import type { CodeBlock } from '../lib/page';
  import CodeFrame from './CodeFrame.svelte';

  let { block }: { block: CodeBlock } = $props();

  const text = $derived(textOf(block.c));
  const html = $derived(highlight.html(block.lang, text));
</script>

<CodeFrame lang={block.lang} {text}>
  <!-- 강조한 HTML 은 글자가 모두 이스케이프되어 있다 -->
  <pre>{#if html !== null}{@html html}{:else}{text}{/if}</pre>
</CodeFrame>

<style>
  pre { margin: 0; min-height: 1.6em; font: inherit; white-space: pre; tab-size: 4; }
</style>
