<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { kindOf, money, piecesOf, type CellValue, type Column, type Page } from '../lib/page';
  import Tag from '../ui/Tag.svelte';
  import Pieces from './Pieces.svelte';

  interface Props {
    page: Page;
    col: Column;
    value: CellValue | undefined;
  }
  let { page, col, value }: Props = $props();

  const kind = $derived(kindOf(col, value));
</script>

{#if col.t === 'money'}
  {#if typeof value === 'number'}<span class="num" class:danger={value < 0}>{money(value)}</span>{/if}
{:else if col.t === 'datetime'}
  {#if typeof value === 'string'}<span class="num">{dateLabel(value)}</span>{/if}
{:else if col.t === 'kind'}
  {#if kind}<Tag {kind} />{/if}
{:else if col.t === 'content'}
  <Pieces {page} pieces={piecesOf(value)} />
{/if}
