<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../../lib/api';
  import { fade } from '../../lib/motion';
  import { EVERY, KIND_LABEL, byLayer, company, kindLabel, relLabel, type Layer, type MemoryGraph, type MemoryName } from '../../lib/pensieve';
  import { href, router } from '../../stores/route.svelte';
  import Button from '../../ui/Button.svelte';
  import LayerTag from './LayerTag.svelte';
  import { arrange } from './layout';

  let graph = $state.raw<MemoryGraph | null>(null);
  let failed = $state(false);
  let width = $state(0);

  async function load(): Promise<void> {
    failed = false;
    try {
      graph = await api<MemoryGraph>('/api/pensieve/graph');
    } catch {
      failed = true;
    }
  }
  onMount(() => void load());

  const layers = $derived(byLayer(graph?.memories ?? []));
  /** 거르는 계층. 주소의 계층이 고르기 칸에 없으면 내 기억으로 본다 */
  const only = $derived<Layer>(router.query.layer === EVERY || layers.some((g) => g.layer === router.query.layer) ? (router.query.layer ?? '') : '');
  /** 속하지 않은 팀의 기억은 모든 기억이나 그 팀을 골랐을 때만 그린다 */
  const wide = $derived(only === EVERY || (graph?.memories ?? []).some((m) => m.other_team && layerOf(m) === only));
  const pool = $derived((graph?.memories ?? []).filter((m) => wide || !m.other_team));
  const byId = $derived(new Map(pool.map((m) => [m.id, m])));
  const links = $derived((graph?.links ?? []).filter((l) => byId.has(l.from) && byId.has(l.to)));
  const linked = $derived(new Set(links.flatMap((l) => [l.from, l.to])));
  const drawn = $derived(pool.filter((m) => linked.has(m.id)));
  /** 고른 기억. 그림에 없는 것은 고르지 않은 것으로 본다 */
  const picked = $derived(router.query.pick && linked.has(router.query.pick) ? router.query.pick : null);
  const alone = $derived(byLayer(pool.filter((m) => !linked.has(m.id) && shows(m))));
  const plan = $derived(
    width > 0 && drawn.length > 0
      ? arrange(
          drawn.map((m) => m.id),
          links,
          new Map(drawn.filter((m) => m.kind === 'project').map((m) => [m.id, labelWidth(short(m.title))])),
          width,
        )
      : null,
  );

  const lines = $derived(
    links.flatMap((l) => {
      const a = plan?.spots.get(l.from);
      const b = plan?.spots.get(l.to);
      return a && b ? [{ l, a, b }] : [];
    }),
  );
  const dots = $derived(
    drawn.flatMap((m) => {
      const at = plan?.spots.get(m.id);
      return at ? [{ m, at }] : [];
    }),
  );

  const near = $derived(picked === null ? [] : links.filter((l) => l.from === picked || l.to === picked));
  const lit = $derived(new Set(picked === null ? [] : [picked, ...near.flatMap((l) => [l.from, l.to])]));
  /** 고른 기억에서 본 상대를 관계 이름으로 묶은 것 */
  const others = $derived.by(() => {
    const groups = new Map<string, MemoryName[]>();
    for (const l of near) {
      const out = l.from === picked;
      const m = byId.get(out ? l.to : l.from);
      const rel = relLabel(l.rel, out ? 'out' : 'in');
      if (m) groups.set(rel, [...(groups.get(rel) ?? []), m]);
    }
    return [...groups];
  });
  const chosen = $derived(picked === null ? undefined : byId.get(picked));

  const layerOf = (m: MemoryName): Layer => m.layer ?? 'personal';
  const shows = (m: MemoryName): boolean => only === '' || only === EVERY || layerOf(m) === only;
  const tone = (m: MemoryName): string => (layerOf(m) === 'all' ? 'all' : layerOf(m) === 'personal' ? 'mine' : 'team');
  /** 그림에는 설명을 뺀 이름만 단다 */
  const short = (title: string): string => title.split('(')[0]!.trim();
  /** 이름표의 어림 폭(px). 한글은 넓고 나머지는 좁다 */
  const labelWidth = (name: string): number => [...name].reduce((n, ch) => n + (/[가-힣]/.test(ch) ? 13 : 8), 0);
  const dim = (m: MemoryName): boolean => (picked === null ? !shows(m) : !lit.has(m.id));

  function pick(id: string): void {
    router.set({ pick: picked === id ? null : id });
  }
  function unpick(): void {
    if (picked !== null) router.set({ pick: null });
  }
  /** 펼친 계층 묶음 */
  const opened = $derived(new Set((router.query.open ?? '').split(',').filter(Boolean)));
  function fold(layer: Layer, open: boolean): void {
    if (opened.has(layer) === open) return;
    const next = new Set(opened);
    if (open) next.add(layer);
    else next.delete(layer);
    router.set({ open: [...next].join(',') }, true);
  }
  /** 점과 고른 기억 상자 밖을 누르면 고르기를 푼다. 링크와 단추는 제 할 일만 한다. 누른 것이 그사이 화면에서 빠져도 알 수 있게 지나온 길로 본다 */
  function outside(e: MouseEvent): void {
    if (!e.composedPath().some((n) => n instanceof Element && n.matches('.spot, .chosen, a, button, select, summary'))) unpick();
  }
  function onkeydown(e: KeyboardEvent, id: string): void {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    e.preventDefault();
    pick(id);
  }
</script>

{#snippet mark(m: MemoryName, x: number, y: number)}
  {#if m.kind === 'project'}<circle class={tone(m)} cx={x} cy={y} r="13" />
  {:else if m.kind === 'case'}<rect class={tone(m)} x={x - 6.5} y={y - 6.5} width="13" height="13" rx="2" />
  {:else if m.kind === 'chore'}<path class={tone(m)} d="M{x} {y - 8}L{x + 8} {y + 6}H{x - 8}Z" />
  {:else}<circle class={tone(m)} cx={x} cy={y} r="7" />{/if}
{/snippet}

<svelte:window onkeydown={(e) => e.key === 'Escape' && unpick()} onclick={outside} />

<section>
  {#if failed}
    <div class="note" in:fade>
      <p>기억을 불러오지 못했어요.</p>
      <Button onclick={() => void load()}>다시 시도</Button>
    </div>
  {:else if graph}
    <div class="tools">
      <select aria-label="계층으로 거르기" value={only} onchange={(e) => router.set({ layer: e.currentTarget.value, pick: null })}>
        <option value="">내 기억</option>
        <option value={EVERY}>모든 기억</option>
        {#each layers as g (g.layer)}<option value={g.layer}>{g.name}</option>{/each}
      </select>
      <ul class="legend" aria-label="점의 뜻">
        <li><svg viewBox="0 0 16 16"><circle class="all" cx="8" cy="8" r="6" /></svg>{company()}</li>
        <li><svg viewBox="0 0 16 16"><circle class="team" cx="8" cy="8" r="6" /></svg>팀</li>
        <li><svg viewBox="0 0 16 16"><circle class="mine" cx="8" cy="8" r="6" /></svg>개인</li>
        <li class="gap"><svg viewBox="0 0 16 16"><circle class="plain" cx="8" cy="8" r="7" /></svg>{KIND_LABEL.project}</li>
        <li><svg viewBox="0 0 16 16"><circle class="plain" cx="8" cy="8" r="4.5" /></svg>{KIND_LABEL.rule}</li>
        <li><svg viewBox="0 0 16 16"><rect class="plain" x="3" y="3" width="10" height="10" rx="2" /></svg>{KIND_LABEL.case}</li>
      </ul>
    </div>

    <div class="draw" bind:clientWidth={width}>
      {#if plan}
        <svg class="graph" width={plan.width} height={plan.height} viewBox="0 0 {plan.width} {plan.height}" role="group" aria-label="기억 사이의 관계">
          {#each lines as { l, a, b } (l.from + l.rel + l.to)}
            <line class={{ also: l.rel === 'related', off: picked !== null ? l.from !== picked && l.to !== picked : only !== '' }} x1={a.x} y1={a.y} x2={b.x} y2={b.y} />
          {/each}
          {#each dots as { m, at } (m.id)}
            <g class={['spot', { off: dim(m), on: picked === m.id }]} role="button" tabindex="0" aria-label={m.title} aria-pressed={picked === m.id} onclick={() => pick(m.id)} onkeydown={(e) => onkeydown(e, m.id)}>
              <title>{m.title}</title>
              <circle class="hit" cx={at.x} cy={at.y} r="16" />
              {@render mark(m, at.x, at.y)}
            </g>
          {/each}
          {#each dots as { m, at } (m.id)}
            {#if m.kind === 'project'}<text class={{ off: dim(m) }} x={at.x} y={at.y + 28}>{short(m.title)}</text>{/if}
          {/each}
        </svg>
      {:else if drawn.length === 0}
        <p class="note">아직 서로 이어진 기억이 없어요.</p>
      {/if}
    </div>

    {#if chosen}
      <aside class="pop chosen" aria-label="고른 기억" aria-live="polite">
        <div class="line">
          <LayerTag layer={chosen.layer} name={chosen.layer_name} />
          <span class="sub">{kindLabel(chosen.kind)}</span>
          <span class="grow"></span>
          <Button small variant="ghost" onclick={unpick}>닫기</Button>
        </div>
        <a class="name" href={href({ name: 'memory', id: chosen.id })}>{chosen.title}</a>
        {#if others.length > 0}
          <div class="near">
            {#each others as [rel, items] (rel)}
              <p class="sub">{rel}</p>
              <ul>
                {#each items as m (m.id)}<li><button type="button" onclick={() => pick(m.id)}>{m.title}</button></li>{/each}
              </ul>
            {/each}
          </div>
        {/if}
      </aside>
    {/if}

    {#if alone.length > 0}
      <h2 class="disp">이어지지 않은 기억</h2>
      <p class="sub small">다른 기억과 관계가 없어 그림에 넣지 않았어요.</p>
      {#each alone as g (g.layer)}
        <details open={opened.has(g.layer)} ontoggle={(e) => fold(g.layer, e.currentTarget.open)}>
          <summary><LayerTag layer={g.layer} name={g.name} /><span class="num">{g.items.length}개</span></summary>
          <ul class="rest">
            {#each g.items as m (m.id)}<li><span class="sub">{kindLabel(m.kind)}</span><a href={href({ name: 'memory', id: m.id })}>{m.title}</a></li>{/each}
          </ul>
        </details>
      {/each}
    {/if}
  {/if}
</section>

<style>
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 20px; margin-top: 20px; }
  select { min-height: max(32px, calc(var(--tap) - 8px)); max-width: 220px; padding: 0 8px; border: 1px solid var(--line); border-radius: var(--r); background: var(--bg); color: var(--ink); font: inherit; font-size: var(--fs-small); }
  ul { list-style: none; }
  .legend { display: flex; flex-wrap: wrap; gap: 4px 12px; color: var(--sub); font-size: var(--fs-small); }
  .legend li { display: inline-flex; align-items: center; gap: 5px; }
  .legend .gap { margin-left: 8px; }
  .legend svg { width: 16px; height: 16px; }
  .draw { margin-top: 12px; }
  .graph { display: block; }
  .all { fill: var(--ink); stroke: var(--bg); stroke-width: 2; }
  .team { fill: var(--g2); stroke: var(--menc); stroke-width: 1.5; }
  .mine { fill: var(--bg); stroke: var(--sub); stroke-width: 2; }
  .plain { fill: none; stroke: var(--sub); stroke-width: 1.5; }
  line { stroke: var(--focus); stroke-width: 1.5; }
  .also { stroke-dasharray: 4 4; }
  .spot { cursor: pointer; outline: none; }
  .hit { fill: transparent; }
  .on .hit, .spot:focus-visible .hit { fill: var(--sel); stroke: var(--ink); stroke-width: 1.5; }
  text { fill: var(--ink); stroke: var(--bg); stroke-width: 4px; paint-order: stroke; font-size: var(--fs-small); font-weight: 600; text-anchor: middle; pointer-events: none; }
  .off { opacity: 0.18; }
  .chosen { position: sticky; bottom: max(12px, env(safe-area-inset-bottom)); z-index: 10; margin-top: 12px; padding: 12px 16px; }
  .line { display: flex; align-items: center; gap: 8px; font-size: var(--fs-small); }
  .name { display: block; margin-top: 4px; font-weight: 600; overflow-wrap: anywhere; text-decoration: underline; text-underline-offset: 3px; }
  .near { max-height: 26vh; margin-top: 8px; overflow-y: auto; font-size: var(--fs-small); }
  .rest li { display: flex; gap: 8px; align-items: baseline; }
  .rest .sub { flex-shrink: 0; }
  .near button { min-height: 32px; padding: 4px 0; text-align: left; overflow-wrap: anywhere; }
  h2 { margin-top: 32px; font-size: var(--fs-h3); }
  .small { font-size: var(--fs-small); }
  details { margin-top: 10px; border-top: 1px solid var(--line); }
  summary { display: flex; align-items: center; gap: 8px; min-height: var(--tap); cursor: pointer; font-size: var(--fs-small); }
  summary::after { content: '펼치기'; margin-left: auto; color: var(--sub); }
  details[open] summary::after { content: '접기'; }
  .rest { padding-bottom: 8px; font-size: var(--fs-small); }
  .rest a { padding: 5px 0; overflow-wrap: anywhere; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 12vh; color: var(--sub); text-align: center; }
  /* 아래 제목의 위 여백 32px 와 더해 위아래가 같다 */
  .draw .note { padding: 64px 0 32px; }
  @media (hover: hover) {
    .near button:hover, .rest a:hover { text-decoration: underline; text-underline-offset: 3px; }
    .spot:hover .hit { fill: var(--sel); }
  }
</style>
