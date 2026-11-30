<script lang="ts">
  import { spanLabel } from '../lib/dates';
  import { EVENT_STATUSES, type Column, type TableDoc } from '../lib/doc';
  import type { CalEntry } from '../lib/events';
  import { edits } from '../stores/edits.svelte';
  import CheckBox from './CheckBox.svelte';
  import Choices from './Choices.svelte';
  import DocLink from './DocLink.svelte';
  import RowFields from './RowFields.svelte';

  interface Props {
    entry: CalEntry;
    /** 표의 달력 보기일 때 행 전체를 보여 줄 표 */
    table?: TableDoc;
    /** 일정이 든 문서로 가는 링크를 보일지 */
    linked?: boolean;
    onattach: (table: TableDoc, rowId: string, column: Column) => void;
  }
  let { entry, table, linked = false, onattach }: Props = $props();
</script>

{#if entry.row && table?.data}
  {@const row = entry.row}
  <RowFields doc={table} {row} onattach={(c) => onattach(table, row.id, c)} />
{:else}
  <dl>
    <dt>{entry.column ?? '때'}</dt>
    <dd>{spanLabel(entry.start, entry.end)}</dd>
    {#if entry.place}<dt>장소</dt><dd>{entry.place}</dd>{/if}
    <!-- 표에서 온 날짜의 값은 그 표에서 바꾼다 -->
    {#if entry.column === undefined}
      <dt class="tall">상태</dt>
      <dd>
        <Choices
          label="상태"
          options={EVENT_STATUSES}
          value={entry.status ? [entry.status] : []}
          onset={(v) => edits.event(entry, entry.id, 'status', typeof v === 'string' ? v : null)}
        />
      </dd>
      <dt>끝</dt>
      <dd><CheckBox checked={entry.done === true} label="끝" onset={(v) => edits.event(entry, entry.id, 'done', v)} /></dd>
    {/if}
    {#if entry.memo}<dt>메모</dt><dd class="memo">{entry.memo}</dd>{/if}
    {#if linked}<dt>문서</dt><dd><DocLink path={entry.path} /></dd>{/if}
  </dl>
{/if}

<style>
  dl { display: grid; grid-template-columns: auto minmax(0, 1fr); margin: 0; }
  dt, dd { margin: 0; padding: 9px 0; border-bottom: 1px solid var(--border); min-width: 0; overflow-wrap: anywhere; }
  dt { color: var(--text-sub); padding-right: 18px; }
  .memo { white-space: pre-wrap; }
  /* 누르는 칸이 있는 줄은 이름을 그 높이에 맞춘다 */
  .tall { padding-top: calc(25px - 0.75em); }
  @media (pointer: coarse), (max-width: 1023.98px) {
    .tall { padding-top: calc(31px - 0.75em); }
  }
</style>
