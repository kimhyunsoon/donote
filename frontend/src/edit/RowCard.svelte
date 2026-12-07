<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { COLUMN_TYPES } from '../lib/columns';
  import { labelOf, own, type Row, type Table } from '../lib/page';
  import type { Editor } from '../stores/editor.svelte';
  import Button from '../ui/Button.svelte';
  import Icon from '../ui/Icon.svelte';
  import Cell from './Cell.svelte';

  interface Props {
    editor: Editor;
    block: string;
    id: string;
    table: Table;
    row: Row;
    /** 새 행이면 첫 내용 칸을 바로 고친다 */
    fresh: boolean;
    onremove: () => void;
    onundo: (e: KeyboardEvent) => boolean;
  }
  let { editor, block, id, table, row, fresh, onremove, onundo }: Props = $props();

  let cells: Record<string, Cell | undefined> = $state({});

  const clashes = $derived(editor.clashes.get(id));

  onMount(() => {
    const first = table.cols.find((c) => c.t === 'content') ?? table.cols[0];
    if (first) void tick().then(() => (fresh ? cells[first.id]?.enter() : cells[first.id]?.focus()));
  });

  function step(col: string, by: -1 | 1): void {
    const next = table.cols[table.cols.findIndex((c) => c.id === col) + by];
    if (next) cells[next.id]?.focus();
  }

  /** 고치는 글의 위아래 끝에서는 위아래 칸으로 */
  function arrow(col: string, by: number, x: number | null): boolean {
    const next = by === 0 ? undefined : table.cols[table.cols.findIndex((c) => c.id === col) + by];
    if (next) cells[next.id]?.arrive(0, by, x);
    return next !== undefined;
  }

  function onkey(col: string, e: KeyboardEvent): void {
    if (e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
    if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return;
    step(col, e.key === 'ArrowUp' ? -1 : 1);
    e.preventDefault();
    e.stopPropagation();
  }

  function clashed(col: string): boolean {
    return clashes !== undefined && (clashes.has(`cell ${row.id} ${col}`) || clashes.has(`row ${row.id}`) || clashes.has(`col ${col}`));
  }
</script>

<!-- 시트는 블럭 밖에 뜨므로 뷰어가 사진의 자리를 알 수 있게 블럭을 적는다 -->
<div class="card-rows" data-photos={block}>
  {#each table.cols as c (c.id)}
    <div class="field">
      <span class="label sub"><Icon name={COLUMN_TYPES[c.t].icon} size={17} /><span class="one">{labelOf(c)}</span></span>
      <Cell
        bind:this={cells[c.id]}
        {editor}
        {block}
        table={id}
        row={row.id}
        col={c}
        value={own(row, c.id)}
        tag="div"
        tabindex={0}
        clashed={clashed(c.id)}
        onkey={(e) => onkey(c.id, e)}
        onarrow={(_, dy, x) => arrow(c.id, dy, x)}
        {onundo}
      />
    </div>
  {/each}
  <div class="foot"><Button small variant="ghost" icon="trash" onclick={onremove}>행 지우기</Button></div>
</div>

<style>
  .card-rows { padding: 4px; font-size: var(--fs-menu); }
  .field { display: grid; grid-template-columns: 104px minmax(0, 1fr); align-items: start; gap: 8px; }
  .label { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 8px 0 8px 6px; font-size: var(--fs-small); }
  .one { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .field :global(.cell) { min-height: 38px; padding: 7px 10px; border-radius: var(--rc); }
  .field :global(.cell.check) { display: flex; align-items: center; }
  .foot { display: flex; justify-content: flex-end; margin-top: 6px; padding-top: 6px; border-top: 1px solid var(--line); }
  @media (hover: hover) {
    .field :global(.cell:hover:not(.editing)) { background: var(--sel); }
  }
</style>
