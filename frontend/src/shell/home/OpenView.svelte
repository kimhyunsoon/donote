<script lang="ts">
  import { iconOf, own, titleOf, type PageNode } from '../../lib/page';
  import { dateLabel } from '../../lib/dates';
  import { follow } from '../../lib/follow.svelte';
  import { home } from '../../stores/home.svelte';
  import { library } from '../../stores/library.svelte';
  import { href } from '../../stores/route.svelte';
  import Emoji from '../../ui/Emoji.svelte';
  import Preview from './Preview.svelte';

  // 안쪽 페이지로 가는 길에 스친 이름으로 바뀌지 않게 조금 기다린다
  const REST = 90;

  let wanted = $state<string | null>(null);
  let inner = $state<string | null>(null);
  let root: HTMLElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;

  const nodes = $derived(library.tree.nodes);
  const picked = $derived(nodes.find((n) => n.id === wanted) ?? nodes[0]);
  const shown = $derived(picked?.children.find((c) => c.id === inner) ?? picked);
  const preview = $derived(shown && own(home.data.pages, shown.id));

  function name(n: PageNode): string {
    return n.broken ? '열 수 없는 페이지' : titleOf(n);
  }

  function pick(id: string, child: string | null = null): void {
    clearTimeout(timer);
    wanted = id;
    inner = child;
  }

  function over(id: string): void {
    clearTimeout(timer);
    timer = setTimeout(() => pick(id), REST);
  }

  function links(side: 'outer' | 'inner'): HTMLElement[] {
    return [...(root?.querySelectorAll<HTMLElement>(`.${side} a`) ?? [])];
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const at = document.activeElement;
    if (at !== document.body && !root?.contains(at)) return;
    const outer = links('outer');
    const now = outer.find((a) => a.dataset.id === picked?.id);
    let to: HTMLElement | undefined;
    if (at === document.body) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') to = now;
    } else {
      const inside = links('inner');
      const list = inside.includes(at as HTMLElement) ? inside : outer;
      const i = list.indexOf(at as HTMLElement);
      if (e.key === 'ArrowDown') to = list[i + 1];
      else if (e.key === 'ArrowUp') to = list[i - 1];
      else if (e.key === 'ArrowRight' && list === outer) to = inside[0];
      else if (e.key === 'ArrowLeft' && list === inside) to = now;
    }
    if (!to && !e.key.startsWith('Arrow')) return;
    e.preventDefault();
    to?.focus();
  }

  let outer: HTMLElement | undefined = $state();
  follow(() => outer, 'data-id', () => library.tree);
</script>

<svelte:window {onkeydown} />

<div class="open" bind:this={root}>
  <div class="outer">
    <p class="sub label">페이지</p>
    <ul bind:this={outer}>
      {#each nodes as n (n.id)}
        <li>
          <a
            class:on={n.id === picked?.id}
            data-id={n.id}
            href={href({ name: 'page', id: n.id })}
            onpointerenter={() => over(n.id)}
            onpointerleave={() => clearTimeout(timer)}
            onfocus={() => pick(n.id)}><Emoji of={iconOf(n)} size={26} /><span>{name(n)}</span></a
          >
        </li>
      {/each}
    </ul>
  </div>
  <div class="inner">
    {#if picked && picked.children.length > 0}
      <p class="sub label">안쪽 페이지</p>
      <ul>
        {#each picked.children as c (c.id)}
          <li>
            <a
              class:on={c.id === inner}
              href={href({ name: 'page', id: c.id })}
              onpointerenter={() => pick(picked.id, c.id)}
              onfocus={() => pick(picked.id, c.id)}><Emoji of={iconOf(c)} /><span>{name(c)}</span></a
            >
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if shown}
    <div class="side">
      <div class="card">
        <Emoji of={iconOf(shown)} size={56} />
        <h2 class="disp">{name(shown)}</h2>
        {#if preview?.at}<p class="sub num at">{dateLabel(preview.at)}</p>{/if}
        {#if preview}<Preview {preview} />{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .open { display: grid; grid-template-columns: minmax(0, 420fr) minmax(0, 300fr) minmax(0, 384fr); grid-template-areas: 'outer inner side'; gap: clamp(24px, 3.9vw, 56px); }
  .outer { grid-area: outer; }
  .inner { grid-area: inner; }
  .side { grid-area: side; }
  /* 사이드 패널 옆이 좁으면 안쪽 페이지를 아래로 내린다 */
  @media (max-width: 1279.98px) {
    .open { grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); grid-template-areas: 'outer side' 'inner side'; row-gap: 20px; }
  }
  /* 섹션 이름은 최근 방문과 같은 모양이다 */
  .label { margin-bottom: 10px; font-size: var(--fs-small); font-weight: 500; }
  a { display: flex; align-items: center; min-width: 0; }
  a span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* 고른 줄의 바탕이 섹션 이름과 최근 방문 카드의 왼쪽 끝에 맞는다 */
  .outer a { gap: 16px; min-height: 64px; padding: 0 16px; border-radius: var(--r2); font-size: 22px; }
  .outer .on { background: var(--sel); font-size: 24px; font-weight: 600; }
  @media (hover: hover) {
    a:hover { transition: background-color var(--t-fast) var(--ease); }
  }
  .inner a { gap: 14px; min-height: 52px; padding: 0 12px; border-radius: var(--r2); font-size: 17px; }
  .inner .on { background: var(--sel); }
  .side { position: relative; }
  .card { position: sticky; top: 24px; min-height: 520px; padding: 32px; }
  h2 { margin: 8px 0 4px; font-size: 26px; overflow-wrap: anywhere; }
  .at { margin-bottom: 18px; font-size: var(--fs-small); }
  @media (max-width: 1279.98px) {
    .card { padding: 24px; }
  }
</style>
