<script lang="ts">
  import { cellOf, type Row } from '../lib/doc';
  import type { DocRef } from '../lib/chat';
  import { spanLabel } from '../lib/dates';
  import { briefColumns, itemName } from '../lib/items';
  import { iconOf } from '../lib/tree';
  import Cell from '../parts/Cell.svelte';
  import Icon from '../parts/Icon.svelte';
  import { library } from '../stores/library.svelte';
  import { refDocs } from '../stores/ref-docs.svelte';
  import { href } from '../stores/route.svelte';

  let { target }: { target: DocRef } = $props();

  const MAX = 5;

  const node = $derived(library.find(target.path));
  const doc = $derived(refDocs.get(target.path));
  const columns = $derived(doc?.kind === 'table' ? (doc.data?.columns ?? []) : []);
  const brief = $derived(briefColumns(columns, 3));
  const rows = $derived<Row[]>(doc?.kind === 'table' ? (doc.data?.rows ?? []).filter((r) => target.rowIds.includes(r.id)) : []);
  const events = $derived(doc?.kind === 'cal' ? (doc.data?.events ?? []).filter((e) => target.rowIds.includes(e.id)) : []);
  const more = $derived(Math.max(rows.length, events.length) - MAX);

  $effect(() => {
    void library.tree.commit;
    if (target.rowIds.length > 0) void refDocs.load(target.path);
  });
</script>

{#if node?.type === 'doc'}
  <a class="card" href={href({ name: 'doc', path: node.path })}>
    <span class="head"><Icon name={iconOf(node)} size={20} /><span class="title">{node.title}</span><Icon name="chevron" size={16} /></span>
    {#each rows.slice(0, MAX) as r (r.id)}
      <span class="item">
        <span class="name">{itemName(columns, r)}</span>
        <span class="values">
          <!-- 카드 전체가 링크라 안에 다른 링크를 두지 않는 열만 있다 -->
          {#each brief.filter((c) => cellOf(r, c.key) !== undefined) as c (c.key)}<Cell column={c} value={cellOf(r, c.key)} files={doc?.files ?? {}} />{/each}
        </span>
      </span>
    {/each}
    {#each events.slice(0, MAX) as e (e.id)}
      <span class="item"><span class="name">{e.title}</span><span class="values">{spanLabel(e.start, e.end)}</span></span>
    {/each}
    {#if more > 0}<span class="item values">외 {more}개</span>{/if}
  </a>
{/if}

<style>
  .card { display: block; border: 1px solid var(--border); border-radius: 14px; overflow: hidden; }
  .card:active { background: var(--hover); }
  .head { display: flex; align-items: center; gap: 10px; min-height: 48px; padding: 0 14px; }
  .title { flex: 1; min-width: 0; font-weight: 700; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .item { display: flex; flex-direction: column; gap: 2px; padding: 9px 14px; border-top: 1px solid var(--border); }
  .name { font-weight: 600; overflow-wrap: anywhere; }
  .values { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 12px; font-size: 0.93rem; color: var(--text-sub); }
</style>
