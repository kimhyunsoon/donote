<script lang="ts">
  import { cellOf, fileIn, type Column, type Row, type TableDoc } from '../lib/doc';
  import Cell from '../parts/Cell.svelte';
  import CheckBox from '../parts/CheckBox.svelte';
  import FileChip from '../parts/FileChip.svelte';
  import Icon from '../parts/Icon.svelte';
  import { uploadToCell } from '../stores/attach';
  import { edits } from '../stores/edits.svelte';
  import { droppedFiles, hasFiles } from './drag';

  interface Props {
    doc: TableDoc;
    row: Row;
    column: Column;
    /** 이 칸의 고르기 목록을 연다 */
    onopen: (anchor: HTMLElement) => void;
  }
  let { doc, row, column, onopen }: Props = $props();

  let over = $state(false);

  const value = $derived(cellOf(row, column.key));
  const list = $derived(Array.isArray(value) ? value : []);

  function ondragover(e: DragEvent): void {
    if (column.type !== 'file' || !hasFiles(e) || !e.dataTransfer) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    over = true;
  }

  function ondrop(e: DragEvent): void {
    if (column.type !== 'file' || !hasFiles(e)) return;
    e.preventDefault();
    over = false;
    void uploadToCell(doc, row.id, column.key, droppedFiles(e));
  }
</script>

<td class:number={column.type === 'number'} class:over {ondragover} {ondrop} ondragleave={() => (over = false)}>
  {#if column.type === 'check'}
    <CheckBox checked={value === true} label={column.label} onset={(v) => edits.cell(doc, row.id, column.key, v)} />
  {:else if column.type === 'select' || column.type === 'multi'}
    <button class="pick" aria-label="{column.label} 바꾸기{value === undefined ? '' : `, 지금은 ${[value].flat().join(', ')}`}" onclick={(e) => onopen(e.currentTarget)}><Cell {column} {value} files={doc.files} /></button>
  {:else if column.type === 'file'}
    <div class="files">
      {#each list as ref (ref)}{@const f = fileIn(doc.files, ref)}<FileChip id={f.id} file={f.meta} />{/each}
      <button class="add" aria-label="{column.label} 바꾸기" onclick={(e) => onopen(e.currentTarget)}><Icon name="plus" size={16} /></button>
    </div>
  {:else}
    <Cell {column} {value} files={doc.files} />
  {/if}
</td>

<style>
  td { padding: 8px 10px; border-bottom: 1px solid var(--border); border-right: 1px solid var(--border); vertical-align: top; white-space: pre-wrap; }
  td:last-child { border-right: 0; }
  td:first-child { position: sticky; left: 0; z-index: 1; background: var(--bg); font-weight: 600; }
  td.number { text-align: right; }
  td.over { box-shadow: inset 0 0 0 2px var(--focus); }
  .pick { display: block; width: calc(100% + 12px); min-height: 30px; margin: -4px -6px; padding: 4px 6px; border-radius: 6px; text-align: left; }
  .pick:hover { box-shadow: inset 0 0 0 1px var(--border); }
  .files { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; white-space: normal; }
  .files > :global(.file) { max-width: calc(100% - 32px); }
  .add { width: 28px; height: 28px; display: grid; place-items: center; margin: -3px 0; border-radius: 6px; color: var(--text-sub); }
  .add:hover { background: var(--hover); }
  @media (pointer: coarse) {
    .pick { min-height: 44px; }
    .files > :global(.file) { max-width: calc(100% - 32px); }
  .add { width: 44px; height: 44px; margin: 0; }
  }
</style>
