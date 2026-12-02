<script lang="ts">
  import { PAGE_ICONS, svgOf, type PageIcon } from '../icons';

  // 글 사이의 아이콘. 글자 크기와 색을 따른다
  let { name }: { name: string } = $props();

  const known = $derived(Object.hasOwn(PAGE_ICONS, name) ? (name as PageIcon) : null);
</script>

<!-- 앱에 든 파일만 넣는다 -->
<span class="ico" role="img" aria-label={known ? PAGE_ICONS[known] : '아이콘'}>{@html svgOf(known ?? 'smiley')}</span>

<style>
  .ico { display: inline-block; width: 1.2em; height: 1.2em; margin: 0 0.05em; vertical-align: -0.24em; }
  .ico :global(svg) { display: block; width: 100%; height: 100%; }
</style>
