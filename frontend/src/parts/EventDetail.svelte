<script lang="ts">
  import { spanLabel } from '../lib/dates';
  import type { FileMeta, TableDoc } from '../lib/doc';
  import type { CalEntry } from '../lib/events';
  import CheckMark from './CheckMark.svelte';
  import DocLink from './DocLink.svelte';
  import RowFields from './RowFields.svelte';

  interface Props {
    entry: CalEntry;
    /** 표의 달력 보기일 때 행 전체를 보여 줄 표 */
    table?: TableDoc;
    /** 일정이 든 문서로 가는 링크를 보일지 */
    linked?: boolean;
  }
  let { entry, table, linked = false }: Props = $props();

  const files: Record<string, FileMeta> = $derived(table?.files ?? {});
</script>

{#if entry.row && table?.data}
  <RowFields columns={table.data.columns} row={entry.row} {files} />
{:else}
  <dl>
    <dt>{entry.column ?? '때'}</dt>
    <dd>{spanLabel(entry.start, entry.end)}</dd>
    {#if entry.place}<dt>장소</dt><dd>{entry.place}</dd>{/if}
    {#if entry.status}<dt>상태</dt><dd>{entry.status}</dd>{/if}
    {#if entry.done !== undefined}<dt>끝</dt><dd><CheckMark checked={entry.done} /></dd>{/if}
    {#if entry.memo}<dt>메모</dt><dd class="memo">{entry.memo}</dd>{/if}
    {#if linked}<dt>문서</dt><dd><DocLink path={entry.path} /></dd>{/if}
  </dl>
{/if}

<style>
  dl { display: grid; grid-template-columns: auto 1fr; margin: 0; }
  dt, dd { margin: 0; padding: 9px 0; border-bottom: 1px solid var(--border); min-width: 0; overflow-wrap: anywhere; }
  dt { color: var(--text-sub); padding-right: 18px; }
  .memo { white-space: pre-wrap; }
</style>
