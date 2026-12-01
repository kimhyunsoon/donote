<script lang="ts">
  import { BLOCK_ACTIONS } from '../lib/block-menu';
  import Menu from './Menu.svelte';

  let { focus = false, onpick, onclose }: { focus?: boolean; onpick: (id: string) => void; onclose?: () => void } = $props();
</script>

<Menu label="블럭 메뉴" items={BLOCK_ACTIONS} {focus} {onpick} {onclose} />
