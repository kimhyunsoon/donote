<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import { dateLabel } from '../lib/dates';
  import { fade } from '../lib/motion';
  import { keptNote, type Job, type Names } from '../lib/job';
  import { labelOf, money, own, piecesOf, titleOf, type Block, type CellValue, type Column, type Page, type Row } from '../lib/page';
  import CodeView from '../parts/CodeView.svelte';
  import Pieces from '../parts/Pieces.svelte';

  interface Head {
    title?: string;
    icon?: string | null;
    cols?: Column[];
  }
  interface Item {
    op: 'add' | 'change' | 'remove';
    before?: Block | Row;
    after?: Block | Row;
  }
  interface Doc {
    id: string;
    kind: 'page' | 'table';
    page: string | null;
    title: string | null;
    change: 'added' | 'removed' | 'changed';
    reordered?: boolean;
    before?: Head | null;
    after?: Head | null;
    items?: Item[];
    more?: number;
  }

  let { job }: { job: Job } = $props();

  let docs = $state.raw<Doc[] | null>(null);
  let names = $state.raw<Names>({ pages: {}, files: {}, users: {} });
  let error = $state('');

  const OPS = { add: '넣음', change: '바꿈', remove: '지움' };
  const CHANGES = { added: '새 페이지', removed: '지운 페이지', changed: '' };

  const page = $derived(names as Page);
  /** 페이지마다. 표는 그 표가 놓인 페이지와 함께 보인다 */
  const groups = $derived.by(() => {
    const out = new Map<string, Doc[]>();
    for (const d of docs ?? []) {
      const key = d.page ?? d.id;
      out.set(key, [...(out.get(key) ?? []), d]);
    }
    return [...out.values()].map((list) => list.sort((a, b) => (a.kind === b.kind ? 0 : a.kind === 'page' ? -1 : 1)));
  });

  onMount(async () => {
    // 답만 한 요청은 바꾼 것이 없다
    if (!job.changed) {
      docs = [];
      return;
    }
    try {
      const got = await api<{ docs: Doc[]; names: Names }>(`/api/jobs/${job.id}/diff`);
      names = got.names;
      docs = got.docs;
    } catch (e) {
      error = e instanceof ApiError ? e.message : '바뀐 것을 불러오지 못했어요.';
    }
  });

  /** 글이 없는 블럭에 보일 이름 */
  function nameOf(b: Block): string {
    if (b.t === 'page' || b.t === 'pageref') return titleOf(own(names.pages, b.page) ?? { title: '' });
    if (b.t === 'file') return own(names.files, b.file)?.name ?? '없는 파일';
    if (b.t === 'table') return b.view === 'calendar' ? '캘린더' : '표';
    return '';
  }

  function cells(cols: readonly Column[], r: Row): { col: Column; v: CellValue }[] {
    return cols.flatMap((col) => {
      const v = own(r, col.id);
      return v === undefined ? [] : [{ col, v }];
    });
  }

  function shown(col: Column, v: CellValue): string {
    if (col.t === 'money') return money(v as number);
    if (col.t === 'datetime') return dateLabel(v as string);
    if (col.t === 'check') return '함';
    return col.kinds?.find((k) => k.id === v)?.name ?? '';
  }

  function colNames(h: Head | null | undefined): string {
    return (h?.cols ?? []).map(labelOf).join(', ');
  }
</script>

{#snippet block(b: Block)}
  {#if b.t === 'code'}
    <CodeView block={b} />
  {:else if 'c' in b}
    {#if b.t === 'remind'}<span class="num lead">{dateLabel(b.at)}</span>{/if}{#if b.t === 'check'}<span class="lead sub">{b.on ? '함' : '안 함'}</span>{/if}<Pieces {page} pieces={b.c} />
  {:else}{nameOf(b)}{/if}
{/snippet}

{#snippet row(cols: readonly Column[], r: Row)}
  {#each cells(cols, r) as { col, v } (col.id)}<span class="cell"><span class="sub">{labelOf(col)}</span> {#if col.t === 'content'}<Pieces {page} pieces={piecesOf(v)} />{:else}<span class="num">{shown(col, v)}</span>{/if}</span>{/each}
{/snippet}

{#snippet item(d: Doc, i: Item, side: 'before' | 'after')}
  {@const v = i[side]}
  {#if v && d.kind === 'page'}{@render block(v as Block)}{:else if v}{@render row((d[side]?.cols ?? d.after?.cols ?? d.before?.cols) ?? [], v as Row)}{/if}
{/snippet}

{#if job.reply}<p class="reply">{job.reply}</p>{/if}
{#if job.kept > 0}<p class="sub small">{keptNote(job)}</p>{/if}
{#if error}
  <p class="sub">{error}</p>
{:else if docs}
  <div in:fade>
  {#each groups as list (list[0]?.id)}
    <h3>{list[0]?.title || '제목 없음'} <span class="sub small">{CHANGES[list[0]?.kind === 'page' ? list[0].change : 'changed']}</span></h3>
    <ul>
      {#each list as d (d.id)}
        {#if d.kind === 'page' && d.before && d.after && d.before.title !== d.after.title}
          <li><span class="op">바꿈</span><span class="grow"><s>{d.before.title}</s> {d.after.title}</span></li>
        {/if}
        {#if d.kind === 'table' && colNames(d.before) !== colNames(d.after)}
          <li><span class="op">열</span><span class="grow">{#if d.before}<s>{colNames(d.before)}</s> {/if}{colNames(d.after)}</span></li>
        {/if}
        {#each d.items ?? [] as i, n (n)}
          <li>
            <span class="op">{OPS[i.op]}</span>
            <span class="grow">
              {#if i.op !== 'add'}<s>{@render item(d, i, 'before')}</s>{/if}
              {#if i.op !== 'remove'}<span class="now">{@render item(d, i, 'after')}</span>{/if}
            </span>
          </li>
        {/each}
        {#if d.reordered}<li><span class="op">순서</span><span class="grow">순서를 바꿨어요</span></li>{/if}
        {#if d.more}<li><span class="op"></span><span class="grow sub">그 밖에 {d.more}개</span></li>{/if}
      {/each}
    </ul>
  {/each}
  </div>
{/if}

<style>
  .reply { white-space: pre-wrap; overflow-wrap: anywhere; }
  .small { font-size: var(--fs-small); }
  h3 { margin: 18px 0 4px; font-weight: 600; }
  li { display: flex; gap: 14px; padding: 8px 0; border-top: 1px solid var(--line); font-size: var(--fs-menu); }
  .op { width: 34px; flex-shrink: 0; color: var(--sub); font-size: var(--fs-small); line-height: 1.8; }
  .grow { overflow-wrap: anywhere; }
  s { color: var(--sub); display: block; }
  .now { display: block; }
  .lead { margin-right: 8px; }
  .cell { display: inline-block; margin-right: 14px; }
  .cell .sub { font-size: var(--fs-small); }
</style>
