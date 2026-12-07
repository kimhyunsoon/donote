<script lang="ts">
  import { tick } from 'svelte';
  import { iconOf, own, titleOf, type PageNode } from '../../lib/page';
  import { dateLabel } from '../../lib/dates';
  import { follow } from '../../lib/follow.svelte';
  import { home } from '../../stores/home.svelte';
  import { library } from '../../stores/library.svelte';
  import { href, router } from '../../stores/route.svelte';
  import Emoji from '../../ui/Emoji.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Preview from './Preview.svelte';

  // 줄을 누르면 안쪽 페이지와 미리보기가 바뀌고, 들어가는 것은 줄 오른쪽의 버튼과 미리보기 카드다
  let wanted = $state<string | null>(null);
  let inner = $state<string | null>(null);
  let root: HTMLElement | undefined = $state();

  const nodes = $derived(library.tree.nodes);
  const picked = $derived(nodes.find((n) => n.id === wanted) ?? nodes[0]);
  const shown = $derived(picked?.children.find((c) => c.id === inner) ?? picked);
  const preview = $derived(shown && own(home.data.pages, shown.id));

  function name(n: PageNode): string {
    return n.broken ? '열 수 없는 페이지' : titleOf(n);
  }

  function pick(id: string, child: string | null = null): void {
    wanted = id;
    inner = child;
  }

  /** 안쪽 페이지를 다시 누르면 바깥 페이지의 미리보기로 돌아간다 */
  function pickInner(id: string): void {
    if (!picked) return;
    pick(picked.id, inner === id ? null : id);
  }

  /** 카드 안의 링크를 누른 것은 그 링크에 맡긴다 */
  function enter(e: MouseEvent): void {
    if (!shown || (e.target as Element).closest('a')) return;
    router.go({ name: 'page', id: shown.id });
  }

  function links(side: 'outer' | 'inner'): HTMLElement[] {
    return [...(root?.querySelectorAll<HTMLElement>(`.${side} .pick`) ?? [])];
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
      else if (e.key === 'ArrowRight' && list === outer) {
        // 초점이 있는 줄을 고른 뒤 그 안쪽 페이지로 간다
        const id = (at as HTMLElement).dataset.id;
        e.preventDefault();
        if (id && id !== picked?.id) pick(id);
        void tick().then(() => links('inner')[0]?.focus());
        return;
      }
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
        <li class="row" class:on={n.id === picked?.id}>
          <button type="button" class="pick" data-id={n.id} aria-pressed={n.id === picked?.id} onclick={() => pick(n.id)}><Emoji of={iconOf(n)} size={26} /><span>{name(n)}</span></button>
          <a class="go" href={href({ name: 'page', id: n.id })} aria-label="{name(n)} 열기"><Icon name="caret-right" size={20} /></a>
        </li>
      {/each}
    </ul>
  </div>
  <div class="inner">
    {#if picked && picked.children.length > 0}
      <p class="sub label">안쪽 페이지</p>
      <ul>
        {#each picked.children as c (c.id)}
          <li class="row" class:on={c.id === inner}>
            <button type="button" class="pick" aria-pressed={c.id === inner} onclick={() => pickInner(c.id)}><Emoji of={iconOf(c)} /><span>{name(c)}</span></button>
            <a class="go" href={href({ name: 'page', id: c.id })} aria-label="{name(c)} 열기"><Icon name="caret-right" size={18} /></a>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if shown}
    <div class="side">
      <!-- 카드를 누르면 그 페이지로 간다. 키보드와 새 탭은 제목 링크가 맡는다 -->
      <div class="card" onclick={enter} role="presentation">
        <Emoji of={iconOf(shown)} size={56} />
        <h2 class="disp"><a href={href({ name: 'page', id: shown.id })}>{name(shown)}</a></h2>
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
  .row { position: relative; display: flex; align-items: center; border-radius: var(--r2); transition: background-color var(--t-fast) var(--ease); }
  .pick { display: flex; flex: 1; align-items: center; min-width: 0; text-align: left; border-radius: inherit; }
  .pick span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* 고른 줄의 바탕이 섹션 이름과 최근 방문 카드의 왼쪽 끝에 맞는다. 오른쪽은 이동 버튼 자리다 */
  .outer .pick { gap: 16px; min-height: 64px; padding: 0 52px 0 16px; font-size: 22px; }
  .outer .on { background: var(--sel); }
  .outer .on .pick { font-size: 24px; font-weight: 600; }
  .inner .pick { gap: 14px; min-height: 52px; padding: 0 48px 0 12px; font-size: 17px; }
  .inner .on { background: var(--sel); }
  .go { position: absolute; right: 8px; display: grid; place-items: center; width: 36px; height: 36px; border-radius: 50%; color: var(--sub); opacity: 0; transition: opacity var(--t-fast) var(--ease), background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .inner .go { width: 32px; height: 32px; }
  .row:focus-within .go { opacity: 1; }
  @media (hover: hover) {
    .row:hover { background: var(--sel); }
    .row:hover .go { opacity: 1; }
    .go:hover { background: var(--raise); color: var(--ink); }
  }
  /* 손으로 쓰는 기기는 늘 보인다 */
  @media (hover: none) {
    .go { opacity: 1; }
  }
  .side { position: relative; }
  .card { position: sticky; top: 24px; min-height: 520px; padding: 32px; border-radius: var(--r2); cursor: pointer; transition: background-color var(--t-fast) var(--ease); }
  @media (hover: hover) {
    .card:hover { background: var(--sel); }
  }
  h2 { margin: 8px 0 4px; font-size: 26px; overflow-wrap: anywhere; }
  h2 a { color: inherit; }
  .at { margin-bottom: 18px; font-size: var(--fs-small); }
  @media (max-width: 1279.98px) {
    .card { padding: 24px; }
  }
</style>
