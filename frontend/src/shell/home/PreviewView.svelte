<script lang="ts">
  import { untrack } from 'svelte';
  import PagePicker from '../../edit/PagePicker.svelte';
  import { dateLabel } from '../../lib/dates';
  import { hold, type Press } from '../../lib/hold';
  import { flip } from '../../lib/motion';
  import { iconOf, own, titleOf, type PageName, type PageNode } from '../../lib/page';
  import { home } from '../../stores/home.svelte';
  import { library } from '../../stores/library.svelte';
  import { pageActions } from '../../stores/page-actions.svelte';
  import { href, router } from '../../stores/route.svelte';
  import { toast } from '../../stores/toast.svelte';
  import { viewport } from '../../stores/viewport.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Emoji from '../../ui/Emoji.svelte';
  import Menu from '../../ui/Menu.svelte';
  import Popover from '../../ui/Popover.svelte';
  import PageHold from './PageHold.svelte';
  import Preview from './Preview.svelte';

  let width = $state(0);
  let root: HTMLElement | undefined = $state();

  const count = $derived(width >= 1000 ? 3 : width >= 640 ? 2 : 1);

  // 왼쪽에서 오른쪽으로 줄마다 채워 순서대로 보인다
  const columns = $derived.by(() => {
    const out = Array.from({ length: count }, () => [] as PageNode[]);
    library.tree.nodes.forEach((n, i) => out[i % count]?.push(n));
    return out;
  });

  /** 이만큼 움직여야 끌기로 본다 */
  const SLOP = 5;

  let open = $state.raw<{ what: 'menu' | 'move'; id: string; el: HTMLElement } | null>(null);
  let held = $state.raw<{ id: string; x: number; y: number; pointer: number } | null>(null);
  let dragging = $state<string | null>(null);
  let target = $state.raw<{ id: string; where: 'before' | 'after' | 'in' } | null>(null);
  let moved = false;
  let pressed = $state.raw<Press<string> | null>(null);

  function heldAt(t: Element): { what: string; el: HTMLElement } | null {
    const card = t.closest<HTMLElement>('[data-card]');
    const id = card?.dataset.card;
    if (!card || !id || t.closest('.more') || library.tree.nodes.find((n) => n.id === id)?.broken !== false) return null;
    return { what: id, el: card };
  }

  // 순서가 바뀌면 카드가 옛 자리에서 옮겨 간다
  let play: (() => void) | null = null;
  $effect.pre(() => {
    void library.tree;
    void count;
    untrack(() => {
      // 처음 그린 뒤에 생기고 없어지는 카드만 옅게 오고 간다
      const shown = root?.querySelector('[data-card]') != null;
      if (root) play = flip(root, 'data-card', { enter: shown, exit: shown });
    });
  });
  $effect(() => {
    void library.tree;
    void count;
    untrack(() => {
      play?.();
      play = null;
    });
  });

  function down(e: PointerEvent, n: PageNode): void {
    if (!viewport.desktop || e.pointerType !== 'mouse' || e.button !== 0) return;
    if ((e.target as Element).closest('button')) return;
    held = { id: n.id, x: e.clientX, y: e.clientY, pointer: e.pointerId };
  }

  function move(e: PointerEvent): void {
    if (!held || e.pointerId !== held.pointer) return;
    if (!dragging) {
      if (Math.hypot(e.clientX - held.x, e.clientY - held.y) < SLOP) return;
      dragging = held.id;
      open = null;
      root?.setPointerCapture(e.pointerId);
    }
    const el = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-card]');
    const id = el?.dataset.card;
    if (!el || !id || id === dragging || !root?.contains(el)) {
      target = null;
      return;
    }
    const r = el.getBoundingClientRect();
    const at = (e.clientX - r.left) / r.width;
    const broken = library.tree.nodes.find((n) => n.id === id)?.broken ?? true;
    target = { id, where: at < 0.25 ? 'before' : at > 0.75 ? 'after' : broken ? (at < 0.5 ? 'before' : 'after') : 'in' };
  }

  function up(e: PointerEvent): void {
    if (!held || e.pointerId !== held.pointer) return;
    const id = dragging;
    const to = target;
    cancel();
    if (root?.hasPointerCapture(e.pointerId)) root.releasePointerCapture(e.pointerId);
    if (!id) return;
    moved = true;
    if (to) void drop(id, to);
  }

  function cancel(): void {
    held = null;
    dragging = null;
    target = null;
  }

  async function drop(id: string, to: NonNullable<typeof target>): Promise<void> {
    const list = library.tree.nodes.filter((n) => n.id !== id);
    if (to.where === 'in') {
      const into = list.find((n) => n.id === to.id);
      if (into && (await pageActions.move(id, to.id))) told(into);
      return;
    }
    const i = list.findIndex((n) => n.id === to.id);
    const after = to.where === 'after' ? to.id : (list[i - 1]?.id ?? null);
    const now = library.tree.nodes.findIndex((n) => n.id === id);
    if ((library.tree.nodes[now - 1]?.id ?? null) === after) return;
    await pageActions.move(id, null, after);
  }

  function told(to: PageName): void {
    toast.show(`${titleOf(to)} 로 옮겼어요.`, 5000, { label: '열기', run: () => router.go({ name: 'page', id: to.id }) });
  }

  async function send(id: string, to: PageName): Promise<void> {
    open = null;
    if (await pageActions.move(id, to.id)) told(to);
  }

  function pick(o: { id: string; el: HTMLElement }, what: string): void {
    if (what === 'move') open = { what: 'move', ...o };
    else {
      open = null;
      void pageActions.remove(o.id);
    }
  }

  // 끈 뒤의 누름은 페이지를 열지 않는다
  function onclickcapture(e: MouseEvent): void {
    if (!moved) return;
    moved = false;
    e.preventDefault();
    e.stopPropagation();
  }

  // 보이는 자리에서 가장 가까운 카드로 옮겨 간다
  function onkeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && dragging) {
      e.preventDefault();
      cancel();
      return;
    }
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

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="grid"
  class:dragging={dragging !== null}
  bind:clientWidth={width}
  bind:this={root}
  style:--n={count}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={cancel}
  onlostpointercapture={() => dragging && cancel()}
  {onclickcapture}
  use:hold={{ find: heldAt, onhold: (p) => (pressed = p) }}
>
  {#each columns as nodes, i (i)}
    <div class="col">
      {#each nodes as n (n.id)}
        {@const p = own(home.data.pages, n.id)}
        {@const name = n.broken ? '열 수 없는 페이지' : titleOf(n)}
        <div
          class="card"
          data-card={n.id}
          class:held={n.id === dragging}
          class:into={target?.id === n.id && target.where === 'in'}
          class:before={target?.id === n.id && target.where === 'before'}
          class:after={target?.id === n.id && target.where === 'after'}
          class:on={open?.id === n.id}
          onpointerdown={(e) => down(e, n)}
          role="presentation"
        >
          <a href={href({ name: 'page', id: n.id })} draggable="false"><span class="tile"><Emoji of={iconOf(n)} size={26} /></span><span class="name">{name}</span></a>
          {#if !n.broken}
            <button type="button" class="more" aria-label="{name} 메뉴" onclick={(e) => (open = open?.id === n.id ? null : { what: 'menu', id: n.id, el: e.currentTarget })}><Icon name="dots-three" size={22} /></button>
          {/if}
          {#if p}<Preview preview={p} />{/if}
          {#if p?.at}<p class="sub num at">{dateLabel(p.at)}</p>{/if}
        </div>
      {/each}
    </div>
  {/each}
</div>

{#if pressed}
  {#key pressed}<PageHold press={pressed} onclose={() => (pressed = null)} />{/key}
{/if}

{#if open?.what === 'menu'}
  {@const o = open}
  <Popover label="페이지 메뉴" anchor={o.el} width={240} onclose={() => (open = null)}>
    <Menu
      label="페이지 메뉴"
      focus
      items={[...(viewport.desktop ? [{ id: 'move', label: '다른 페이지로 옮기기', icon: 'arrow-bend-up-right' as const }] : []), { id: 'remove', label: '지우기', icon: 'trash', danger: true }]}
      onpick={(what) => pick(o, what)}
      onclose={() => (open = null)}
    />
  </Popover>
{:else if open?.what === 'move'}
  {@const o = open}
  <PagePicker label="넣을 페이지" anchor={o.el} without={[o.id]} onpick={(to) => void send(o.id, to)} onclose={() => (open = null)} />
{/if}

<style>
  .grid { display: grid; grid-template-columns: repeat(var(--n), minmax(0, 1fr)); gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 24px; min-width: 0; }
  .card { position: relative; padding: 22px 24px; font-size: var(--fs-menu); transition: border-color var(--t-fast) var(--ease), opacity var(--t-fast) var(--ease), box-shadow var(--t-fast) var(--ease); }
  .dragging { cursor: grabbing; user-select: none; -webkit-user-select: none; }
  .held { opacity: 0.4; }
  .into { border-color: var(--acc); box-shadow: inset 0 0 0 1px var(--acc); }
  .before::before, .after::before { content: ''; position: absolute; top: 8px; bottom: 8px; width: 3px; border-radius: 2px; background: var(--acc); }
  .before::before { left: -14px; }
  .after::before { right: -14px; }
  .more { position: absolute; z-index: 1; top: 14px; right: 14px; display: grid; place-items: center; width: 36px; height: 36px; border-radius: var(--r); color: var(--ink); opacity: 0; transition: opacity var(--t-fast) var(--ease), background-color var(--t-fast) var(--ease); }
  .card:focus-within .more, .on .more { opacity: 1; }
  /* 카드 전체가 눌린다 */
  a { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; padding-right: 34px; outline: none; }
  a::after { content: ''; position: absolute; inset: 0; border-radius: var(--r2); }
  a:focus-visible::after { outline: 2px solid var(--focus); outline-offset: 2px; }
  @media (pointer: coarse) {
    a:focus-visible::after { outline: none; }
  }
  .name { min-width: 0; font-size: var(--fs-h3); font-weight: 600; line-height: 1.35; overflow-wrap: anywhere; }
  .at { margin-top: 14px; font-size: var(--fs-small); }
  @media (hover: hover) {
    .card:hover { border-color: var(--sub); }
    .card:hover .more { opacity: 1; }
    .more:hover { background: var(--sel); }
    .dragging .card:hover:not(.into) { border-color: var(--line); }
  }
  @media (hover: none) {
    .more { opacity: 1; }
  }
  @media (max-width: 1023.98px) {
    .grid, .col { gap: 14px; }
    .card { padding: 14px 16px; }
    .more { top: 6px; right: 6px; }
  }
  /* 꾹 누르면 페이지 메뉴가 뜬다. 기기의 링크 메뉴와 글 고르기는 띄우지 않는다 */
  @media (hover: none) {
    .card { -webkit-touch-callout: none; -webkit-user-select: none; user-select: none; }
  }
</style>
