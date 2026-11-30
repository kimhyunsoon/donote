<script lang="ts">
  import { cellOf, type Column, type TableDoc } from '../lib/doc';
  import { fromRows, nameOf } from '../lib/events';
  import { arrange } from '../lib/rows';
  import Cell from '../parts/Cell.svelte';
  import Icon from '../parts/Icon.svelte';
  import RowFields from '../parts/RowFields.svelte';
  import { addToCell } from '../stores/attach';
  import { calState } from '../stores/calendar.svelte';
  import { tableView } from '../stores/table-view.svelte';
  import CalendarView from './CalendarView.svelte';
  import Sheet from './Sheet.svelte';
  import TableOptions from './TableOptions.svelte';
  import UploadSheet from './UploadSheet.svelte';

  let { doc }: { doc: TableDoc } = $props();

  const view = $derived(tableView(doc.path));
  const columns = $derived(doc.data?.columns ?? []);
  const rows = $derived(arrange(doc.data?.rows ?? [], columns, view.sort, view.filters));
  const views = $derived(view.views(doc));
  const current = $derived(view.current(doc));
  const entries = $derived(current.kind === 'calendar' && doc.data ? fromRows(doc.path, doc.rev, { ...doc.data, rows }, current.date) : []);

  // 카드에는 이름(첫 열), 첫 선택 열, 그다음으로 짧게 보이는 열 두 개
  const shown = $derived(view.shown(columns).slice(1));
  const status = $derived(shown.find((c) => c.type === 'select'));
  const extra = $derived(shown.filter((c) => c !== status && ['number', 'date', 'text', 'multi', 'select'].includes(c.type)).slice(0, 2));

  const active = $derived(view.activeFilters(columns));
  const open = $derived(doc.data?.rows.find((r) => r.id === view.openRow) ?? null);
  let options = $state(false);
  let attaching = $state.raw<{ rowId: string; column: Column } | null>(null);

  function filled(cs: Column[], row: (typeof rows)[number]): Column[] {
    return cs.filter((c) => cellOf(row, c.key) !== undefined);
  }
</script>

<div class="bar">
  {#if views.length > 1}
    <div class="views" role="group" aria-label="보기">
      {#each views as v, i (i)}
        <button class:on={i === view.view} aria-pressed={i === view.view} onclick={() => view.pick(i)}>{v.name}</button>
      {/each}
    </div>
  {/if}
  <span class="count">{rows.length}개</span>
  <button class="options" onclick={() => (options = true)}>
    <Icon name="filter" size={18} />{active > 0 ? `정렬과 필터 ${active}` : '정렬과 필터'}
  </button>
</div>

{#if current.kind === 'calendar'}
  <CalendarView cal={calState(`${doc.path}#${current.date}`, entries)} {entries} table={doc} />
{:else if doc.data}
  <ul>
    {#each rows as r (r.id)}
      <li>
        <button class="card" onclick={() => (view.openRow = r.id)}>
          <span class="top">
            <span class="name">{nameOf(doc.data, r)}</span>
            {#if status && cellOf(r, status.key) !== undefined}<Cell column={status} value={cellOf(r, status.key)} files={doc.files} />{/if}
          </span>
          {#if filled(extra, r).length > 0}
            <span class="extra">
              {#each filled(extra, r) as c (c.key)}
                <span class="pair"><span class="label">{c.label}</span><Cell column={c} value={cellOf(r, c.key)} files={doc.files} /></span>
              {/each}
            </span>
          {/if}
        </button>
      </li>
    {:else}
      <li class="empty">{active > 0 ? '조건에 맞는 행이 없어요' : '아직 행이 없어요'}</li>
    {/each}
  </ul>
  {#if open}
    <Sheet title={nameOf(doc.data, open)} onclosed={() => (view.openRow = null)}>
      <RowFields {doc} row={open} onattach={(column) => (attaching = { rowId: open.id, column })} />
    </Sheet>
  {/if}
{/if}
{#if attaching}
  {@const at = attaching}
  <UploadSheet title={at.column.label} onuploaded={(list) => addToCell(doc, at.rowId, at.column.key, list)} onclosed={() => (attaching = null)} />
{/if}
{#if options}<TableOptions {columns} {view} onclosed={() => (options = false)} />{/if}

<style>
  .bar { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; margin-bottom: 12px; }
  .views { display: flex; gap: 2px; padding: 3px; border-radius: 12px; background: var(--hover); max-width: 100%; overflow-x: auto; }
  .views button { min-height: 44px; padding: 0 16px; border-radius: 10px; color: var(--text-sub); white-space: nowrap; }
  .views .on { background: var(--bg); color: var(--text); font-weight: 600; }
  .count { color: var(--text-sub); font-size: 0.93rem; }
  .options { display: flex; align-items: center; gap: 6px; margin-left: auto; min-height: 44px; padding: 0 14px; border: 1px solid var(--border); border-radius: 22px; white-space: nowrap; }
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(300px, 100%), 1fr)); gap: 10px; }
  .card { display: flex; flex-direction: column; gap: 8px; width: 100%; height: 100%; min-height: 64px; padding: 14px 16px; border: 1px solid var(--border); border-radius: 14px; text-align: left; }
  .card:active { background: var(--hover); }
  .top { display: flex; align-items: flex-start; justify-content: space-between; gap: 10px; }
  .name { font-weight: 700; font-size: 1.07rem; min-width: 0; overflow-wrap: anywhere; }
  .top > :global(.tag) { flex-shrink: 0; max-width: 45%; margin-top: 2px; }
  .extra { display: flex; flex-wrap: wrap; gap: 4px 18px; }
  .pair { display: flex; gap: 6px; min-width: 0; max-width: 100%; }
  .label { color: var(--text-sub); flex-shrink: 0; }
  .empty { padding: 20vh 0; color: var(--text-sub); text-align: center; }
</style>
