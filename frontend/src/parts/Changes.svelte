<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api } from '../lib/api';
  import type { ChangedDoc, ChangedItem, Changes } from '../lib/chat';
  import { cellOf, type Column, type Row } from '../lib/doc';
  import { EVENT_COLUMNS, itemName } from '../lib/items';
  import { iconOf } from '../lib/tree';
  import { library } from '../stores/library.svelte';
  import { href } from '../stores/route.svelte';
  import Cell from './Cell.svelte';
  import Icon from './Icon.svelte';

  let { jobId }: { jobId: number } = $props();

  const LABELS = { added: '새 문서', removed: '지움', changed: '고침', moved: '옮김' } as const;
  const OPS = { add: '추가', remove: '지움', change: '고침' } as const;
  const MARKS = { same: ' ', add: '+', remove: '-' } as const;

  let found = $state.raw<Changes | null>(null);
  let error = $state('');

  async function load(): Promise<void> {
    error = '';
    try {
      found = await api<Changes>(`/api/jobs/${jobId}/diff`);
    } catch (e) {
      error = e instanceof ApiError ? e.message : '변경 내용을 불러오지 못했어요';
    }
  }

  onMount(() => void load());

  function columnsOf(d: ChangedDoc): Column[] {
    return d.kind === 'cal' ? EVENT_COLUMNS : (d.columns ?? []);
  }

  function same(a: unknown, b: unknown): boolean {
    return JSON.stringify(a) === JSON.stringify(b);
  }

  /** 보여 줄 칸. 고친 것은 달라진 칸만, 나머지는 값이 있는 칸 */
  function fields(columns: Column[], i: ChangedItem): Column[] {
    const { before, after } = i;
    if (before && after) return columns.filter((c) => !same(cellOf(before, c.key), cellOf(after, c.key)));
    const row = before ?? after;
    return row ? columns.slice(1).filter((c) => cellOf(row, c.key) !== undefined) : [];
  }

  function nameOf(columns: Column[], i: ChangedItem): string {
    const row: Row | undefined = i.after ?? i.before;
    return row ? itemName(columns, row) : '';
  }

  function notes(d: ChangedDoc): string[] {
    const out = [];
    if (d.titleBefore !== undefined) out.push(`제목이 "${d.titleBefore}" 에서 바뀌었어요`);
    if (d.columnsChanged) out.push('표의 열이 바뀌었어요');
    if (d.viewsChanged) out.push('표의 보기가 바뀌었어요');
    if (d.reordered) out.push('순서가 바뀌었어요');
    return out;
  }
</script>

{#if error}
  <p class="sub">{error}</p>
  <button class="btn-line" onclick={() => void load()}>다시 시도</button>
{:else if found}
  {#each found.docs as d (d.path)}
    {@const columns = columnsOf(d)}
    <section>
      <h3>
        <Icon name={iconOf({ type: 'doc', kind: d.kind })} size={16} />
        {#if library.find(d.path)}<a href={href({ name: 'doc', path: d.path })}>{d.title}</a>{:else}<span>{d.title}</span>{/if}
        <span class="label">{LABELS[d.change]}</span>
      </h3>
      {#each notes(d) as n (n)}<p class="note">{n}</p>{/each}
      {#if d.lines && d.lines.length > 0}
        <div class="lines">
          {#each d.lines as group, g (g)}
            {#if g > 0}<div class="gap" aria-hidden="true"></div>{/if}
            {#each group as l, i (i)}<div class="line {l.op}"><span class="mark" aria-label={l.op === 'same' ? undefined : OPS[l.op]}>{MARKS[l.op]}</span><span class="text">{l.text}</span></div>{/each}
          {/each}
        </div>
      {/if}
      {#each d.items ?? [] as i, n (n)}
        <div class="item {i.op}">
          <p class="name"><span class="mark">{OPS[i.op]}</span><span>{nameOf(columns, i)}</span></p>
          <dl>
            {#each fields(columns, i) as c (c.key)}
              <dt>{c.label}</dt>
              <dd>
                {#if i.before && i.after}
                  <span class="old">{#if cellOf(i.before, c.key) === undefined && c.type !== 'check'}비어 있음{:else}<Cell column={c} value={cellOf(i.before, c.key)} files={found.files} />{/if}</span>
                  <span class="to" aria-label="에서">→</span>
                  <span>{#if cellOf(i.after, c.key) === undefined && c.type !== 'check'}비어 있음{:else}<Cell column={c} value={cellOf(i.after, c.key)} files={found.files} />{/if}</span>
                {:else}
                  <Cell column={c} value={cellOf((i.after ?? i.before)!, c.key)} files={found.files} />
                {/if}
              </dd>
            {/each}
          </dl>
        </div>
      {/each}
      {#if d.more}<p class="note">그 밖에 {d.more}개가 더 있어요</p>{/if}
    </section>
  {/each}
{/if}

<style>
  section + section { margin-top: 14px; padding-top: 14px; border-top: 1px solid var(--border); }
  h3 { display: flex; align-items: center; gap: 8px; margin: 0 0 6px; font-size: 0.97rem; font-weight: 600; min-width: 0; }
  h3 a, h3 span:not(.label) { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  h3 a { text-decoration: underline; text-underline-offset: 3px; text-decoration-color: var(--text-sub); }
  .label { flex-shrink: 0; padding: 0 8px; border-radius: 5px; background: var(--hover); font-size: 0.83rem; font-weight: 500; }
  .note, .sub { font-size: 0.9rem; color: var(--text-sub); }
  .lines { border: 1px solid var(--border); border-radius: 8px; overflow: hidden; font-size: 0.9rem; }
  .line { display: flex; gap: 8px; padding: 2px 8px; min-height: 1.5em; }
  .line .mark { width: 10px; flex-shrink: 0; text-align: center; color: var(--text-sub); white-space: pre; }
  .text { min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .line.add { background: color-mix(in srgb, var(--tag2) 70%, transparent); }
  .line.remove { background: color-mix(in srgb, var(--tag5) 70%, transparent); }
  .gap { height: 1px; background: var(--border); margin: 4px 0; }
  .item { padding: 8px 10px; border: 1px solid var(--border); border-radius: 8px; }
  .item + .item { margin-top: 6px; }
  .name { display: flex; align-items: baseline; gap: 8px; font-weight: 600; overflow-wrap: anywhere; }
  .name .mark { flex-shrink: 0; padding: 0 7px; border-radius: 5px; font-size: 0.8rem; font-weight: 500; background: var(--tag0); }
  .add .name .mark { background: var(--tag2); }
  .remove .name .mark { background: var(--tag5); }
  dl { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 3px 12px; margin: 0; font-size: 0.9rem; }
  dl:not(:empty) { margin-top: 4px; }
  dt { color: var(--text-sub); }
  dd { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 8px; margin: 0; min-width: 0; overflow-wrap: anywhere; white-space: pre-wrap; }
  .old { color: var(--text-sub); }
  .to { color: var(--text-sub); }
</style>
