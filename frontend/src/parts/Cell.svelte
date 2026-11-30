<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import type { CellValue, Column, FileMeta } from '../lib/doc';
  import { targetOf } from '../lib/target';
  import CheckMark from './CheckMark.svelte';
  import DocLink from './DocLink.svelte';
  import FileChip from './FileChip.svelte';
  import Tag from './Tag.svelte';
  import WebLink from './WebLink.svelte';

  interface Props {
    column: Column;
    value: CellValue | undefined;
    files: Record<string, FileMeta>;
  }
  let { column, value, files }: Props = $props();

  const list = $derived(Array.isArray(value) ? value : []);
  const target = $derived(typeof value === 'string' ? targetOf(value) : null);

  function fileOf(ref: string): FileMeta | undefined {
    const t = targetOf(ref);
    return t.type === 'file' && Object.hasOwn(files, t.id) ? files[t.id] : undefined;
  }

  function host(url: string): string {
    return url.replace(/^https?:\/\/(www\.)?/i, '').replace(/\/$/, '');
  }
</script>

{#if column.type === 'check'}
  <CheckMark checked={value === true} />
{:else if value === undefined}
  <span class="none"></span>
{:else if column.type === 'number'}
  <span class="num">{Number(value).toLocaleString('ko-KR', { maximumFractionDigits: 20 })}{column.unit ?? ''}</span>
{:else if column.type === 'select'}
  <Tag label={String(value)} index={(column.options ?? []).indexOf(String(value))} />
{:else if column.type === 'multi'}
  <span class="list">{#each list as v (v)}<Tag label={v} index={(column.options ?? []).indexOf(v)} />{/each}</span>
{:else if column.type === 'file'}
  <span class="list">{#each list as v (v)}<FileChip file={fileOf(v)} />{/each}</span>
{:else if column.type === 'date'}
  <span class="num">{dateLabel(String(value))}</span>
{:else if column.type === 'url' && target?.type === 'web'}
  <WebLink url={target.url}>{host(target.url)}</WebLink>
{:else if column.type === 'doc' && target?.type === 'doc'}
  <DocLink path={target.path} />
{:else}
  <span class="text">{String(value)}</span>
{/if}

<style>
  .num { font-variant-numeric: tabular-nums; }
  .list { display: inline-flex; flex-wrap: wrap; gap: 4px; max-width: 100%; }
  .text { white-space: inherit; overflow-wrap: anywhere; }
</style>
