<script lang="ts">
  import { labelOf, money, sumOf, type Page, type Row, type Table } from '../lib/page';
  import RowCards from './RowCards.svelte';

  interface Props {
    page: Page;
    table: Table;
    rows: readonly Row[];
    /** 필터로 가려진 행이 있을 수 있는지 */
    filtered: boolean;
    oncheck: ((row: string, col: string, on: boolean) => void) | undefined;
  }
  let { page, table, rows, filtered, oncheck }: Props = $props();

  const amounts = $derived(table.cols.filter((c) => c.t === 'money'));
  const label = $derived(filtered ? '보이는 행 합계' : '합계');
</script>

{#if rows.length > 0}
  <RowCards {page} {table} {rows} {oncheck} />
{:else}
  <p class="sub">{table.rows.length > 0 ? '필터에 맞는 행이 없어요' : '아직 행이 없어요'}</p>
{/if}
{#if table.rows.length > 0}
  {#each amounts as c (c.id)}
    <p class="sum"><span class="sub">{amounts.length > 1 ? `${labelOf(c)} ${label}` : label}</span><span class="num">{money(sumOf(rows, c))}</span></p>
  {/each}
{/if}

<style>
  .sum { display: flex; justify-content: space-between; padding: 12px 17px 0; font-weight: 600; }
</style>
