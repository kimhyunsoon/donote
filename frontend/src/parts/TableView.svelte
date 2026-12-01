<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { kindOf, labelOf, money, own, piecesOf, sumOf, type Page, type Table } from '../lib/page';
  import Tag from '../ui/Tag.svelte';
  import CheckMark from './CheckMark.svelte';
  import Pieces from './Pieces.svelte';

  let { page, table }: { page: Page; table: Table } = $props();

  const sums = $derived(table.cols.some((c) => c.t === 'money'));
</script>

<div class="tbwrap">
  <table class="tb">
    <thead>
      <tr>{#each table.cols as c (c.id)}<th class:r={c.t === 'money'}>{labelOf(c)}</th>{/each}</tr>
    </thead>
    <tbody>
      {#each table.rows as r (r.id)}
        <tr>
          {#each table.cols as c (c.id)}
            {@const v = own(r, c.id)}
            {#if c.t === 'money'}
              <td class="r" class:danger={typeof v === 'number' && v < 0}>{typeof v === 'number' ? money(v) : ''}</td>
            {:else if c.t === 'check'}
              <td><CheckMark checked={v === true} label="{labelOf(c)} {v === true ? '함' : '안 함'}" /></td>
            {:else if c.t === 'datetime'}
              <td class="n">{typeof v === 'string' ? dateLabel(v) : ''}</td>
            {:else if c.t === 'kind'}
              {@const k = kindOf(c, v)}
              <td>{#if k}<Tag kind={k} />{/if}</td>
            {:else}
              <td class="text"><Pieces {page} pieces={piecesOf(v)} /></td>
            {/if}
          {/each}
        </tr>
      {:else}
        <tr><td class="sub" colspan={table.cols.length}>아직 행이 없어요</td></tr>
      {/each}
    </tbody>
    {#if sums && table.rows.length > 0}
      <tfoot>
        <tr>
          {#each table.cols as c, i (c.id)}
            {#if c.t === 'money'}<td class="r">{money(sumOf(table.rows, c))}</td>{:else}<td class="sub">{i === 0 ? '합계' : ''}</td>{/if}
          {/each}
        </tr>
      </tfoot>
    {/if}
  </table>
</div>

<style>
  .text { min-width: 132px; }
</style>
