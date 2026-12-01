<script lang="ts">
  import { BLOCK_ACTIONS } from '../lib/block-menu';
  import type { MenuItem } from '../lib/menu';
  import Menu from './Menu.svelte';

  interface Props {
    focus?: boolean;
    /** 이 블럭에만 있는 것 */
    own?: readonly MenuItem[];
    onpick: (id: string) => void;
    onclose?: () => void;
  }
  let { focus = false, own = [], onpick, onclose }: Props = $props();
</script>

<Menu label="블럭 메뉴" items={[...own, ...BLOCK_ACTIONS]} {focus} {onpick} {onclose} />
