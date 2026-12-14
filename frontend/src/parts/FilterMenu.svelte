<script lang="ts">
  import type { MenuItem } from '../lib/menu';
  import { labelOf, type Column } from '../lib/page';
  import { choicesOf, chosen, isRangeCol, type TableLook } from '../lib/table-view';
  import { tableLooks } from '../stores/table-looks.svelte';
  import Menu from '../ui/Menu.svelte';
  import RangeMenu from './RangeMenu.svelte';

  interface Props {
    table: string;
    col: Column;
    look: TableLook;
    onclose: () => void;
  }
  let { table, col, look, onclose }: Props = $props();

  const ALL = 'all';

  const now = $derived(chosen(col, look));
  // 고를 값의 id 와 겹치지 않게 앞에 글자를 붙인다
  const items = $derived<MenuItem[]>([
    { id: ALL, label: '모두 보기', checked: now.length === 0 },
    ...choicesOf(col).map((c) => ({ id: `=${c.id}`, label: c.label, color: c.color, checked: now.includes(c.id) })),
  ]);

  function pick(id: string): void {
    if (id === ALL) tableLooks.set(table, { filters: { ...look.filters, [col.id]: [] } });
    else tableLooks.toggle(table, col.id, id.slice(1));
  }
</script>

{#if isRangeCol(col)}
  <RangeMenu {table} {col} {look} {onclose} />
{:else}
  <Menu label="{labelOf(col)} 필터" focus {items} onpick={pick} {onclose} />
{/if}
