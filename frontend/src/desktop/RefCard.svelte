<script lang="ts">
  import { cellOf, type Row } from '../lib/doc';
  import type { DocRef } from '../lib/chat';
  import { spanLabel } from '../lib/dates';
  import { briefColumns } from '../lib/items';
  import { iconOf } from '../lib/tree';
  import Cell from '../parts/Cell.svelte';
  import Icon from '../parts/Icon.svelte';
  import { library } from '../stores/library.svelte';
  import { refDocs } from '../stores/ref-docs.svelte';
  import { href } from '../stores/route.svelte';

  let { target }: { target: DocRef } = $props();

  const MAX = 8;

  const node = $derived(library.find(target.path));
  const doc = $derived(refDocs.get(target.path));
  const rows = $derived<Row[]>(doc?.kind === 'table' ? (doc.data?.rows ?? []).filter((r) => target.rowIds.includes(r.id)) : []);
  const events = $derived(doc?.kind === 'cal' ? (doc.data?.events ?? []).filter((e) => target.rowIds.includes(e.id)) : []);
  const columns = $derived.by(() => {
    const all = doc?.kind === 'table' ? (doc.data?.columns ?? []) : [];
    return [...all.slice(0, 1), ...briefColumns(all, 2)];
  });

  $effect(() => {
    void library.tree.commit;
    if (target.rowIds.length > 0) void refDocs.load(target.path);
  });
</script>

{#if node?.type === 'doc'}
  <div class="card">
    <a href={href({ name: 'doc', path: node.path })}><Icon name={iconOf(node)} size={17} /><span>{node.title}</span></a>
    {#if rows.length > 0}
      <div class="scroll">
        <table>
          <thead><tr>{#each columns as c (c.key)}<th class:number={c.type === 'number'}>{c.label}</th>{/each}</tr></thead>
          <tbody>
            {#each rows.slice(0, MAX) as r (r.id)}
              <tr>{#each columns as c (c.key)}<td class:number={c.type === 'number'}><Cell column={c} value={cellOf(r, c.key)} files={doc?.files ?? {}} /></td>{/each}</tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if rows.length > MAX}<p class="more">외 {rows.length - MAX}개</p>{/if}
    {:else if events.length > 0}
      <ul>
        {#each events.slice(0, MAX) as e (e.id)}
          <li><span class="when">{spanLabel(e.start, e.end)}</span><span class="title">{e.title}</span></li>
        {/each}
      </ul>
      {#if events.length > MAX}<p class="more">외 {events.length - MAX}개</p>{/if}
    {/if}
  </div>
{/if}

<style>
  .card { border: 1px solid var(--border); border-radius: 10px; overflow: hidden; }
  a { display: flex; align-items: center; gap: 8px; min-height: 36px; padding: 0 10px; font-weight: 600; font-size: 0.93rem; }
  a:hover { background: var(--hover); }
  a span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .scroll { overflow-x: auto; border-top: 1px solid var(--border); }
  table { width: 100%; border-collapse: collapse; font-size: 0.87rem; }
  th { padding: 4px 10px; text-align: left; font-weight: 500; color: var(--text-sub); white-space: nowrap; }
  td { padding: 5px 10px; border-top: 1px solid var(--border); min-width: 64px; vertical-align: top; overflow-wrap: break-word; }
  td:first-child { font-weight: 600; }
  .number { text-align: right; white-space: nowrap; }
  ul { border-top: 1px solid var(--border); padding: 4px 10px; }
  li { display: flex; flex-direction: column; padding: 4px 0; font-size: 0.9rem; }
  .when { font-size: 0.83rem; color: var(--text-sub); }
  .title { font-weight: 600; overflow-wrap: anywhere; }
  .more { padding: 2px 10px 6px; font-size: 0.83rem; color: var(--text-sub); }
  @media (pointer: coarse) {
    a { min-height: 44px; }
  }
</style>
