<script lang="ts">
  import { type Column, type ColumnType, type Row, type TableDoc } from '../lib/doc';
  import Icon from '../parts/Icon.svelte';
  import type { TableView } from '../stores/table-view.svelte';
  import CellMenu, { type MenuAt } from './CellMenu.svelte';
  import GridCell from './GridCell.svelte';
  import Resizer from './Resizer.svelte';

  interface Props {
    doc: TableDoc;
    rows: Row[];
    view: TableView;
    filtered: boolean;
  }
  let { doc, rows, view, filtered }: Props = $props();

  const WIDTHS: Record<ColumnType, number> = {
    text: 200,
    number: 130,
    select: 130,
    multi: 170,
    date: 160,
    check: 84,
    url: 190,
    file: 200,
    doc: 180,
  };
  const RANGE = { min: 72, max: 640 };

  const columns = $derived(view.shown(doc.data?.columns ?? []));

  function widthOf(c: Column): number {
    return view.widths[c.key] ?? WIDTHS[c.type];
  }

  let menu = $state.raw<MenuAt | null>(null);
  const menuRow = $derived(menu && doc.data?.rows.find((r) => r.id === menu?.row));
  const menuColumn = $derived(menu && columns.find((c) => c.key === menu?.key));

  const total = $derived(columns.reduce((sum, c) => sum + widthOf(c), 0));

  function sorted(c: Column): 'ascending' | 'descending' | 'none' {
    if (view.sort?.key !== c.key) return 'none';
    return view.sort.desc ? 'descending' : 'ascending';
  }
</script>

<div class="scroll">
  <table style:width="{total}px">
    <colgroup>{#each columns as c (c.key)}<col style:width="{widthOf(c)}px" />{/each}</colgroup>
    <thead>
      <tr>
        {#each columns as c (c.key)}
          <th class:number={c.type === 'number'} aria-sort={sorted(c)}>
            <button onclick={() => view.cycleSort(c.key)}>
              <span>{c.label}</span>
              {#if view.sort?.key === c.key}<Icon name={view.sort.desc ? 'down' : 'up'} size={14} />{/if}
            </button>
            <div class="grip">
              <Resizer
                label="{c.label} 열 폭"
                value={widthOf(c)}
                range={RANGE}
                direction={1}
                onresize={(w) => view.resize(c.key, w)}
                oncommit={() => view.store()}
              />
            </div>
          </th>
        {/each}
      </tr>
    </thead>
    <tbody>
      {#each rows as r (r.id)}
        <tr>
          {#each columns as c (c.key)}
            <GridCell {doc} row={r} column={c} onopen={(anchor) => (menu = { row: r.id, key: c.key, anchor })} />
          {/each}
        </tr>
      {/each}
    </tbody>
  </table>
  {#if rows.length === 0}<p class="empty">{filtered ? '조건에 맞는 행이 없어요' : '아직 행이 없어요'}</p>{/if}
</div>

{#if menu && menuRow && menuColumn}
  {#key menu}
    <CellMenu {doc} row={menuRow} column={menuColumn} at={menu} onclosed={(at) => menu === at && (menu = null)} />
  {/key}
{/if}

<style>
  .scroll { flex: 1; min-height: 0; overflow: auto; border-top: 1px solid var(--border); overscroll-behavior: contain; }
  table { table-layout: fixed; border-collapse: separate; border-spacing: 0; }
  th {
    position: sticky;
    top: 0;
    z-index: 2;
    padding: 0;
    background: var(--bg);
    border-bottom: 1px solid var(--border);
    font-weight: 500;
    color: var(--text-sub);
    text-align: left;
  }
  th:first-child { position: sticky; left: 0; background: var(--bg); }
  th:first-child { z-index: 3; }
  th button { display: flex; align-items: center; gap: 4px; width: 100%; min-height: 38px; padding: 0 10px; font-size: 0.9rem; }
  th.number button { justify-content: flex-end; }
  th button:hover { background: var(--hover); }
  th span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grip { position: absolute; top: 0; right: 0; bottom: 0; display: flex; }
  .empty { padding: 40px; color: var(--text-sub); text-align: center; }
  @media (pointer: coarse) {
    th button { min-height: 44px; }
  }
</style>
