<script lang="ts">
  import { emojiChar, emojiOf, emojiUrl } from '../icons/emoji';
  import Icon from '../ui/Icon.svelte';

  // 글 사이의 이모지. 글자 크기를 따른다
  let { name }: { name: string } = $props();

  const known = $derived(emojiOf(name));
</script>

{#if known}
  <img class="ico" src={emojiUrl(known)} alt={emojiChar(known)} draggable="false" />
{:else}
  <span class="ico" role="img" aria-label="아이콘"><Icon name="smiley" size={16} /></span>
{/if}

<style>
  .ico { display: inline-block; width: 1.2em; height: 1.2em; margin: 0 0.05em; vertical-align: -0.24em; }
  span.ico :global(.ic) { width: 100% !important; height: 100% !important; }
</style>
