<script lang="ts">
  import { dateLabel } from '../../lib/dates';
  import { KIND_COLOR, areaLabel, kindLabel, relLabel, sourceLabel, subtypeLabel, type MemoryKind, type MemorySheetData } from '../../lib/pensieve';
  import { href } from '../../stores/route.svelte';
  import MemoryBody from './MemoryBody.svelte';

  let { m }: { m: MemorySheetData } = $props();

  const fields = $derived(Object.entries(m.props ?? {}));
  const valueText = (v: unknown): string => (typeof v === 'string' ? v : JSON.stringify(v));
</script>

<div class="sheet">
  <p class="title">{m.title}</p>
  <dl class="facts">
    <dt>종류</dt><dd><span class="kind g{KIND_COLOR[m.kind as MemoryKind] ?? 1}">{kindLabel(m.kind)}</span></dd>
    {#if m.subtype}<dt>구분</dt><dd>{subtypeLabel(m.subtype)}</dd>{/if}
    <dt>영역</dt><dd>{m.areas.map(areaLabel).join(', ')}</dd>
    {#if m.keys.length > 0}<dt>찾기 낱말</dt><dd class="tags">{#each m.keys as t (t)}<span class="tag">#{t}</span>{/each}</dd>{/if}
    <dt>근거</dt><dd>{m.basis === 'ai' ? 'AI 추론' : '사용자가 말하거나 확인함'}</dd>
    {#if m.security}<dt>보안</dt><dd>해당</dd>{/if}
    <dt>검토 기한</dt><dd class="num">{dateLabel(m.review_due)}</dd>
  </dl>

  {#if m.body.length > 0}
    <MemoryBody blocks={m.body} />
  {/if}

  {#if fields.length > 0}
    <p class="label">속성</p>
    <dl class="facts">
      {#each fields as [k, v] (k)}<dt class="code">{k}</dt><dd class="wrap">{valueText(v)}</dd>{/each}
    </dl>
  {/if}

  {#if m.sources.length > 0}
    <p class="label">출처</p>
    <ul class="plain">
      {#each m.sources as s, i (i)}
        <li><span class="src">{sourceLabel(s.kind)}</span>{#if s.ref}<span class="wrap">{s.ref}</span>{/if}{#if s.note}<span class="sub wrap">{s.note}</span>{/if}<span class="sub num">{dateLabel(s.at)}</span></li>
      {/each}
    </ul>
  {/if}

  {#if (m.links ?? []).length > 0}
    <p class="label">관계</p>
    <ul class="plain">
      {#each m.links ?? [] as l (l.id + l.rel + l.dir)}
        <li><span class="sub">{relLabel(l.rel, l.dir)}</span><a class="pageref" href={href({ name: 'memory', id: l.id })}>{l.title}</a></li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .title { font-size: var(--fs-h3); font-weight: 600; overflow-wrap: anywhere; }
  .facts { display: grid; grid-template-columns: max-content 1fr; gap: 6px 16px; margin: 12px 0 16px; font-size: var(--fs-small); }
  .facts dt { color: var(--sub); }
  .facts dd { margin: 0; min-width: 0; }
  .code { font-family: var(--mono, monospace); }
  .wrap { overflow-wrap: anywhere; }
  .kind { padding: 0 8px; border-radius: var(--rt); font-weight: 500; }
  .tags { display: flex; flex-wrap: wrap; gap: 4px 8px; }
  .tag { color: var(--sub); }
  .label { margin-top: 20px; color: var(--sub); font-size: var(--fs-small); font-weight: 500; }
  .plain { display: flex; flex-direction: column; gap: 6px; margin: 8px 0 0; padding: 0; list-style: none; font-size: var(--fs-small); }
  .plain li { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; }
  .src { padding: 0 8px; border: 1px solid var(--line); border-radius: var(--rt); }
  .pageref { border-bottom: 1px solid var(--line); overflow-wrap: anywhere; }
  @media (hover: hover) {
    .pageref:hover { border-color: var(--ink); }
  }
</style>
