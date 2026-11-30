<script lang="ts">
  import { cellOf, type CellValue, type Column, type TableDoc, type Row } from '../lib/doc';
  import { edits } from '../stores/edits.svelte';
  import Cell from './Cell.svelte';
  import CheckBox from './CheckBox.svelte';
  import Choices from './Choices.svelte';
  import FileField from './FileField.svelte';

  interface Props {
    doc: TableDoc;
    row: Row;
    /** 파일 칸에 붙이기. 고르는 방법은 틀마다 다르다 */
    onattach: (column: Column) => void;
  }
  let { doc, row, onattach }: Props = $props();

  function set(key: string, value: CellValue | null): void {
    edits.cell(doc, row.id, key, value);
  }

  function list(v: CellValue | undefined): string[] {
    return Array.isArray(v) ? v : typeof v === 'string' ? [v] : [];
  }
</script>

<dl>
  {#each doc.data?.columns ?? [] as c (c.key)}
    {@const value = cellOf(row, c.key)}
    <dt class:tall={c.type === 'select' || c.type === 'multi' || c.type === 'file'}>{c.label}</dt>
    <dd>
      {#if c.type === 'check'}
        <CheckBox checked={value === true} label={c.label} onset={(v) => set(c.key, v)} />
      {:else if c.type === 'select' || c.type === 'multi'}
        <Choices label={c.label} options={c.options ?? []} value={list(value)} multiple={c.type === 'multi'} onset={(v) => set(c.key, v)} />
      {:else if c.type === 'file'}
        <FileField value={list(value)} files={doc.files} onset={(v) => set(c.key, v)} onattach={() => onattach(c)} />
      {:else}
        <Cell column={c} {value} files={doc.files} />
      {/if}
    </dd>
  {/each}
</dl>

<style>
  dl { display: grid; grid-template-columns: minmax(56px, auto) minmax(0, 1fr); margin: 0; }
  dt, dd { margin: 0; padding: 9px 0; border-bottom: 1px solid var(--border); min-width: 0; }
  dt { color: var(--text-sub); padding-right: 16px; }
  dd { white-space: pre-wrap; min-height: 40px; }
  /* 누르는 칸이 있는 줄은 이름을 그 높이에 맞춘다 */
  .tall { padding-top: calc(25px - 0.75em); }
  @media (pointer: coarse), (max-width: 1023.98px) {
    .tall { padding-top: calc(31px - 0.75em); }
  }
</style>
