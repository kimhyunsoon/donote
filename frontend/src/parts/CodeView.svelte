<script lang="ts">
  import { highlight, MATH } from '../lib/code.svelte';
  import { textOf } from '../lib/pieces';
  import type { CodeBlock } from '../lib/page';
  import CodeFrame from './CodeFrame.svelte';
  import MathView from './MathView.svelte';

  let { block }: { block: CodeBlock } = $props();

  const text = $derived(textOf(block.c));
  const html = $derived(highlight.html(block.lang, text));
  /** 수식으로 그렸으면 원문은 숨긴다 */
  let drawn = $state(false);
</script>

<CodeFrame lang={block.lang} {text}>
  {#if block.lang === MATH}<MathView {text} bind:ok={drawn} />{/if}
  {#if !(block.lang === MATH && drawn)}
    <!-- 강조한 HTML 은 글자가 모두 이스케이프되어 있다 -->
    <pre>{#if html !== null}{@html html}{:else}{text}{/if}</pre>
  {/if}
</CodeFrame>

<style>
  pre { margin: 0; min-height: 1.6em; font: inherit; white-space: pre; tab-size: 4; }
</style>
