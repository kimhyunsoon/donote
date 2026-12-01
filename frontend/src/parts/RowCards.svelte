<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { kindOf, labelOf, money, own, piecesOf, type Page, type Row, type Table } from '../lib/page';
  import { lit } from '../stores/lit.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import Tag from '../ui/Tag.svelte';
  import CheckMark from './CheckMark.svelte';
  import Pieces from './Pieces.svelte';

  interface Props {
    page: Page;
    table: Table;
    rows: readonly Row[];
    /** 상태를 누를 수 있을 때 */
    oncheck: ((row: string, col: string, on: boolean) => void) | undefined;
  }
  let { page, table, rows, oncheck }: Props = $props();

  // 카드의 이름은 첫 내용 열, 오른쪽 위는 첫 금액 열이다. 나머지 열도 모두 보인다
  const name = $derived(table.cols.find((c) => c.t === 'content'));
  const main = $derived(table.cols.find((c) => c.t === 'money'));
  const checks = $derived(table.cols.filter((c) => c.t === 'check'));
  const short = $derived(table.cols.filter((c) => c.t === 'kind' || c.t === 'datetime'));
  const long = $derived(table.cols.filter((c) => c !== name && c !== main && (c.t === 'content' || c.t === 'money')));
  const dates = $derived(table.cols.filter((c) => c.t === 'datetime').length);
</script>

<ul>
  {#each rows as r (r.id)}
    {@const amount = main ? own(r, main.id) : undefined}
    <li class="card" class:lit={lit.rows.has(r.id)} data-row={r.id}>
      <div class="top">
        {#each checks as c (c.id)}
          {@const on = own(r, c.id) === true}
          {@const label = `${labelOf(c)} ${on ? '함' : '안 함'}`}
          {#if oncheck}<CheckBox checked={on} {label} onchange={(v) => oncheck(r.id, c.id, v)} />{:else}<CheckMark checked={on} {label} />{/if}
        {/each}
        <span class="name grow" data-cell={name && `${r.id} ${name.id}`}>{#if name}<Pieces {page} pieces={piecesOf(own(r, name.id))} />{/if}</span>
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
            <span class="grow" data-cell="{r.id} {c.id}">{#if typeof v === 'number'}<span class="num" class:danger={v < 0}>{money(v)}</span>{:else}<Pieces {page} pieces={piecesOf(v)} />{/if}</span>
          </div>
        {/if}
      {/each}
    </li>
  {/each}
</ul>

<style>
  ul { display: flex; flex-direction: column; gap: 10px; }
  .top { display: flex; align-items: flex-start; gap: 10px; }
  .top > :global(.box), .top > :global(button) { margin-top: 3px; }
  .name { font-weight: 600; }
  .short { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 10px; margin-top: 4px; font-size: var(--fs-small); }
  .long { display: flex; gap: 10px; margin-top: 6px; font-size: var(--fs-menu); }
  .label { flex-shrink: 0; min-width: 2.4em; }
</style>
