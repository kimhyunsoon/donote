<script lang="ts">
  import { emojiOf, emojiUrl } from '../icons/emoji';
  import Icon from './Icon.svelte';

  /** 프로필 이모지를 동그라미 안에 둔다. 없으면 기본 사람 모양 */
  let { emoji, size = 28 }: { emoji: string | null | undefined; size?: number } = $props();

  const name = $derived(emojiOf(emoji));
</script>

<span class="avatar" style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#if name}
    <img src={emojiUrl(name)} alt="" width={Math.round(size * 0.64)} height={Math.round(size * 0.64)} draggable="false" />
  {:else}
    <Icon name="user" size={Math.round(size * 0.6)} />
  {/if}
</span>

<style>
  .avatar { display: inline-grid; place-items: center; flex-shrink: 0; border-radius: 50%; background: var(--sel); color: var(--sub); overflow: hidden; }
  img { display: block; }
</style>
