<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { kindOf, labelOf, money, own, piecesOf, sumOf, type Page, type Table } from '../lib/page';
  import Tag from '../ui/Tag.svelte';
  import CheckMark from './CheckMark.svelte';
  import Pieces from './Pieces.svelte';

  let { page, table }: { page: Page; table: Table } = $props();

  // 카드의 이름은 첫 내용 열, 오른쪽 위는 첫 금액 열이다. 나머지 열도 모두 보인다
  const name = $derived(table.cols.find((c) => c.t === 'content'));
  const main = $derived(table.cols.find((c) => c.t === 'money'));
  const checks = $derived(table.cols.filter((c) => c.t === 'check'));
  const short = $derived(table.cols.filter((c) => c.t === 'kind' || c.t === 'datetime'));
  const long = $derived(table.cols.filter((c) => c !== name && c !== main && (c.t === 'content' || c.t === 'money')));
  const dates = $derived(table.cols.filter((c) => c.t === 'datetime').length);
  const amounts = $derived(table.cols.filter((c) => c.t === 'money'));
</script>

<ul>
  {#each table.rows as r (r.id)}
    {@const amount = main ? own(r, main.id) : undefined}
    <li class="card">
      <div class="top">
        {#each checks as c (c.id)}<CheckMark checked={own(r, c.id) === true} label="{labelOf(c)} {own(r, c.id) === true ? '함' : '안 함'}" />{/each}
        <span class="name grow">{#if name}<Pieces {page} pieces={piecesOf(own(r, name.id))} />{/if}</span>
        {#if typeof amount === 'number'}<span class="num" class:danger={amount < 0}>{money(amount)}</span>{/if}
      </div>
      {#if short.some((c) => own(r, c.id) !== undefined)}
        <div class="short">
          {#each short as c (c.id)}
            {@const v = own(r, c.id)}
            {@const k = kindOf(c, v)}
            {#if k}<Tag kind={k} />{:else if c.t === 'datetime' && typeof v === 'string'}<span class="sub num">{dates > 1 ? `${labelOf(c)} ` : ''}{dateLabel(v)}</span>{/if}
          {/each}
        </div>
      {/if}
      {#each long as c (c.id)}
        {@const v = own(r, c.id)}
        {#if v !== undefined}
          <div class="long">
            <span class="sub label">{labelOf(c)}</span>
            <span class="grow">{#if typeof v === 'number'}<span class="num" class:danger={v < 0}>{money(v)}</span>{:else}<Pieces {page} pieces={piecesOf(v)} />{/if}</span>
          </div>
        {/if}
      {/each}
    </li>
  {:else}
    <li class="sub">아직 행이 없어요</li>
  {/each}
</ul>
{#if table.rows.length > 0}
  {#each amounts as c (c.id)}
    <p class="sum"><span class="sub">{amounts.length > 1 ? `${labelOf(c)} 합계` : '합계'}</span><span class="num">{money(sumOf(table.rows, c))}</span></p>
  {/each}
{/if}

<style>
  ul { display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; align-items: flex-start; gap: 10px; }
  .top > :global(.box) { margin-top: 3px; }
  .name { font-weight: 600; }
  .short { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; margin-top: 4px; font-size: var(--fs-small); }
  .long { display: flex; gap: 10px; margin-top: 6px; font-size: var(--fs-menu); }
  .label { flex-shrink: 0; min-width: 2.4em; }
  .sum { display: flex; justify-content: space-between; padding: 12px 17px 0; font-weight: 600; }
</style>
