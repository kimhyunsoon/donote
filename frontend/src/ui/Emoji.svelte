<script lang="ts">
  import { emojiOf, emojiUrl } from '../icons/emoji';
  import Icon from './Icon.svelte';

  /** of 는 저장된 아이콘 이름. 이모지가 아니면 빈 문서 모양이다 */
  let { of, size = 20 }: { of: string | null | undefined; size?: number } = $props();

  const name = $derived(emojiOf(of));
</script>

{#if name}
  <img class="emoji" src={emojiUrl(name)} alt="" width={size} height={size} draggable="false" aria-hidden="true" />
{:else}
  <Icon name="file" {size} />
{/if}

<style>
  .emoji { display: block; flex-shrink: 0; }
</style>
