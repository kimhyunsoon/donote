<script lang="ts">
  import mark from '../icons/logo/mark.svg?raw';
  import text from '../icons/logo/text.svg?raw';

  /** size 는 마크의 높이 */
  let { size = 30, word = true }: { size?: number; word?: boolean } = $props();
</script>

<span class="logo" role="img" aria-label="donote">
  <span class="mark" style:height="{size}px">{@html mark}</span>
  {#if word}<span class="word" style:height="{Math.round(size * 0.67)}px">{@html text}</span>{/if}
</span>

<style>
  .logo { display: inline-flex; align-items: center; gap: 10px; }
  .logo :global(svg) { display: block; height: 100%; width: auto; }
  .logo :global(.face) { fill: var(--bg); }
</style>
