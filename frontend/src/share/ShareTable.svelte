<script lang="ts">
  import { labelOf, own, type Page, type Table } from '../lib/page';
  import CellView from '../parts/CellView.svelte';
  import CheckMark from '../parts/CheckMark.svelte';

  // 공유 화면의 표. 고칠 수 없고 저장한 순서대로 보인다
  let { page, table }: { page: Page; table: Table } = $props();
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
            <td class:r={c.t === 'money'} class={c.t}>
              {#if c.t === 'check'}<CheckMark checked={v === true} label={v === true ? '함' : '안 함'} />{:else}<CellView {page} col={c} value={v} />{/if}
            </td>
          {/each}
        </tr>
      {:else}
        <tr><td class="sub" colspan={table.cols.length}>아직 행이 없어요.</td></tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  td.content { min-width: 132px; }
  td.money { min-width: 84px; }
</style>
