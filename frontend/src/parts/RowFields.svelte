<script lang="ts">
  import { cellOf, type Column, type FileMeta, type Row } from '../lib/doc';
  import Cell from './Cell.svelte';

  interface Props {
    columns: Column[];
    row: Row;
    files: Record<string, FileMeta>;
  }
  let { columns, row, files }: Props = $props();
</script>

<dl>
  {#each columns as c (c.key)}
    <dt>{c.label}</dt>
    <dd><Cell column={c} value={cellOf(row, c.key)} {files} /></dd>
  {/each}
</dl>

<style>
  dl { display: grid; grid-template-columns: minmax(72px, auto) 1fr; margin: 0; }
  dt, dd { margin: 0; padding: 9px 0; border-bottom: 1px solid var(--border); min-width: 0; }
  dt { color: var(--text-sub); padding-right: 16px; }
  dd { white-space: pre-wrap; min-height: 40px; }
</style>
