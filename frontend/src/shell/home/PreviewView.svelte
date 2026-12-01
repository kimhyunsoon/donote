<script lang="ts">
  import { dateLabel } from '../../lib/dates';
  import { iconOf, own, titleOf, type PageNode } from '../../lib/page';
  import { home } from '../../stores/home.svelte';
  import { library } from '../../stores/library.svelte';
  import { href } from '../../stores/route.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Preview from './Preview.svelte';

  const TILES = 4;

  let width = $state(0);
  let root: HTMLElement | undefined = $state();

  const count = $derived(width >= 1000 ? 3 : width >= 640 ? 2 : 1);

  /** 카드의 높이를 어림한 값 */
  function size(n: PageNode): number {
    const p = own(home.data.pages, n.id);
    if (!p) return 4;
    return 4 + p.blocks.reduce((sum, b) => sum + (b.t === 'file' && b.as === 'thumb' ? 5 : b.t === 'table' ? 5 : 1), 0);
  }

  // 낮은 쪽부터 채워 높이를 고르게 한다
  const columns = $derived.by(() => {
    const out = Array.from({ length: count }, () => ({ height: 0, nodes: [] as PageNode[] }));
    for (const n of library.tree.nodes) {
      const low = out.reduce((a, b) => (b.height < a.height ? b : a));
      low.nodes.push(n);
      low.height += size(n);
    }
    return out.map((c) => c.nodes);
  });

  /** 페이지마다 바뀌지 않는 색 */
  function tile(id: string): number {
    let h = 0x811c9dc5;
    for (const c of id) h = Math.imul(h ^ c.charCodeAt(0), 0x01000193);
    return (((h >>> 0) >> 16) & 0xff) % TILES + 1;
  }

  // 보이는 자리에서 가장 가까운 카드로 옮겨 간다
  function onkeydown(e: KeyboardEvent): void {
    if (!e.key.startsWith('Arrow') || e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const at = document.activeElement;
    const all = [...(root?.querySelectorAll<HTMLElement>('a') ?? [])];
    if (at === document.body) {
      e.preventDefault();
      all[0]?.focus();
      return;
    }
    if (!all.includes(at as HTMLElement)) return;
    e.preventDefault();
    const box = (a: Element): DOMRect => (a.closest('.card') as HTMLElement).getBoundingClientRect();
    const me = box(at as Element);
    const across = e.key === 'ArrowLeft' || e.key === 'ArrowRight';
    const sign = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : -1;
    const far = (a: HTMLElement): number => {
      const r = box(a);
      const main = across ? r.left - me.left : r.top - me.top;
      const side = across ? r.top - me.top : r.left - me.left;
      return main * sign <= 1 ? Infinity : across ? Math.abs(main) * 10 + Math.abs(side) : Math.abs(main) + Math.abs(side) * 10;
    };
    const best = all.reduce((a, b) => (far(b) < far(a) ? b : a));
    if (far(best) < Infinity) best.focus();
  }
</script>

<svelte:window {onkeydown} />

<div class="grid" bind:clientWidth={width} bind:this={root} style:--n={count}>
  {#each columns as nodes, i (i)}
    <div class="col">
      {#each nodes as n (n.id)}
        {@const p = own(home.data.pages, n.id)}
        <div class="card">
          <a href={href({ name: 'page', id: n.id })}><span class="tile g{tile(n.id)}"><Icon name={iconOf(n)} /></span><span class="name">{n.broken ? '열 수 없는 페이지' : titleOf(n)}</span></a>
          {#if p}<Preview preview={p} />{/if}
          {#if p?.at}<p class="sub num at">{dateLabel(p.at)}</p>{/if}
        </div>
      {/each}
    </div>
  {/each}
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 24px; min-width: 0; }
  .card { position: relative; padding: 22px 24px; font-size: var(--fs-menu); }
  /* 카드 전체가 눌린다 */
  a { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; outline: none; }
  a::after { content: ''; position: absolute; inset: 0; border-radius: var(--r2); }
  a:focus-visible::after { outline: 2px solid var(--ink); outline-offset: 2px; }
  .name { min-width: 0; font-size: var(--fs-h3); font-weight: 600; line-height: 1.35; overflow-wrap: anywhere; }
  .at { margin-top: 14px; font-size: var(--fs-small); }
  @media (hover: hover) {
    .card:hover { border-color: var(--sub); }
  }
  @media (max-width: 1023.98px) {
    .grid, .col { gap: 14px; }
    .card { padding: 14px 16px; }
  }
</style>
