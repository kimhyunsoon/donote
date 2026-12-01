<script lang="ts">
  import { svgOf, type IconName } from '../icons';

  let { name, size = 20 }: { name: IconName; size?: number } = $props();
</script>

<!-- 앱에 든 파일만 넣는다 -->
<span class="ic" style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html svgOf(name)}</span>

<style>
  .ic { display: block; flex-shrink: 0; }
  .ic :global(svg) { display: block; width: 100%; height: 100%; }
</style>
