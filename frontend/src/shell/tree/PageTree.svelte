<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { emojiOf } from '../../icons/emoji';
  import { HOLD, rollBy, WOBBLE } from '../../edit/drag';
  import { duration, flip, unfold } from '../../lib/motion';
  import { iconOf, titleOf, type PageNode } from '../../lib/page';
  import { createPage } from '../../stores/new-page';
  import { library } from '../../stores/library.svelte';
  import { pageActions } from '../../stores/page-actions.svelte';
  import { prefs } from '../../stores/prefs.svelte';
  import { treeFilter } from '../../stores/tree-filter.svelte';
  import { href, router } from '../../stores/route.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Emoji from '../../ui/Emoji.svelte';
  import IconPicker from '../../ui/IconPicker.svelte';
  import Menu from '../../ui/Menu.svelte';
  import Popover from '../../ui/Popover.svelte';

  interface Props {
    /** 끌어 자리를 바꾼다. 터치는 길게 눌러 끈다 */
    drag?: boolean;
    /** 다른 곳으로 옮겨 갈 수 있는 일은 이것을 거쳐 한다 */
    away?: (run: () => void) => void;
    /** 트리 찾기(treeFilter)로 거른다 */
    filtered?: boolean;
  }
  let { drag: dragProp = false, away = (run) => run(), filtered = false }: Props = $props();

  /** 거르는 중이면 찾은 페이지와 그 조상만 보인다. 펼친 상태는 저장하지 않고 모두 펼쳐 보인다 */
  const filtering = $derived(filtered && treeFilter.active);
  const shown = $derived.by(() => {
    const ids = filtering ? treeFilter.ids : null;
    if (!ids) return null;
    const out = new Set<string>();
    for (const id of ids) for (const p of library.trail(id)) out.add(p.id);
    return out;
  });
  // 거르는 동안은 자리를 옮기지 않는다
  const drag = $derived(dragProp && !filtering);

  // 거르는 동안 문서가 바뀌면 다시 찾는다
  $effect(() => {
    void library.tree;
    if (filtered) untrack(() => treeFilter.refresh());
  });

  function visible(nodes: readonly PageNode[]): readonly PageNode[] {
    const s = shown;
    if (!filtering) return nodes;
    return s ? nodes.filter((n) => s.has(n.id)) : [];
  }

  interface Row {
    node: PageNode;
    depth: number;
    parent: string | null;
    /** 같은 부모 아래의 페이지 */
    family: readonly PageNode[];
  }

  type Where = 'before' | 'after' | 'in';

  /** 한 단계 들여 쓰는 폭 */
  const STEP = 16;
  /** 이만큼 움직여야 끌기로 본다 */
  const SLOP = 4;
  /** 끄는 동안 접힌 페이지 위에 이만큼(ms) 머물면 펼친다 */
  const LINGER = 600;

  let list: HTMLElement | undefined = $state();
  let renaming = $state<string | null>(null);
  let draft = $state('');
  let open = $state.raw<{ what: 'menu' | 'icon'; id: string; el: HTMLElement } | null>(null);
  let held = $state.raw<{ id: string; x: number; y: number; pointer: number; touch: boolean } | null>(null);
  let dragging = $state<string | null>(null);
  let target = $state.raw<{ id: string; where: Where; top: number; left: number } | null>(null);
  let moved = false;
  /** 터치를 길게 누르는 동안 */
  let timer: ReturnType<typeof setTimeout> | undefined;
  let frame = 0;
  let at = { x: 0, y: 0 };
  /** 끄는 동안 머문 접힌 페이지를 펼칠 때까지 */
  let linger: ReturnType<typeof setTimeout> | undefined;
  let lingerOn: string | null = null;

  const view = $derived(router.current);
  const here = $derived(view.name === 'page' ? view.id : null);

  const rows = $derived.by(() => {
    const out: Row[] = [];
    const walk = (nodes: readonly PageNode[], depth: number, parent: string | null): void => {
      for (const node of nodes) {
        out.push({ node, depth, parent, family: nodes });
        if (node.children.length > 0 && prefs.unfolded.has(node.id)) walk(node.children, depth + 1, node.id);
      }
    };
    walk(library.tree.nodes, 0, null);
    return out;
  });

  // 연 페이지까지 한 번 펼치고, 전에 저절로 펼친 것 가운데 이 경로에 없는 것은 접는다. 그 뒤에 접은 것은 그대로 둔다
  let unfoldedFor: string | null = null;
  $effect(() => {
    const id = here;
    void library.tree;
    untrack(() => {
      if (id === null || id === unfoldedFor) return;
      const path = library.trail(id);
      if (path.length === 0) return;
      unfoldedFor = id;
      prefs.followPath(path.slice(0, -1).map((p) => p.id));
      reveal(id);
    });
  });

  // 펼치는 움직임이 끝난 뒤에 연 페이지의 줄이 보이게 트리를 스크롤한다
  let revealing: ReturnType<typeof setTimeout> | undefined;
  function reveal(id: string): void {
    clearTimeout(revealing);
    revealing = setTimeout(() => {
      const el = list?.querySelector<HTMLElement>(`[data-node="${id}"]`);
      const scroller = list ? scrollerOf(list) : null;
      // 닫힌 시트 안처럼 보이지 않는 트리는 건드리지 않는다
      if (!el || !scroller || el.getClientRects().length === 0 || scroller.clientHeight === 0) return;
      const r = el.getBoundingClientRect();
      const box = scroller.getBoundingClientRect();
      if (r.top < box.top) scroller.scrollBy({ top: r.top - box.top, behavior: 'smooth' });
      else if (r.bottom > box.bottom) scroller.scrollBy({ top: r.bottom - box.bottom, behavior: 'smooth' });
    }, drawn ? duration('--t') + 20 : 0);
  }
  $effect(() => () => clearTimeout(revealing));

  // 처음 그릴 때는 움직이지 않는다
  let drawn = false;
  $effect(() => {
    if (library.state === 'ready') untrack(() => void tick().then(() => (drawn = true)));
  });

  /** 하위 페이지 묶음이 한 번에 펴지고 접힌다 */
  function fold(node: Element): ReturnType<typeof unfold> {
    return drawn ? unfold(node) : { duration: 0 };
  }

  // 목록이 바뀌면 자리를 옮겨 간다. 다른 기기의 변경도 같다
  let play: (() => void) | null = null;
  $effect.pre(() => {
    void library.tree;
    untrack(() => {
      if (list) play = flip(list, 'data-node');
    });
  });
  $effect(() => {
    void library.tree;
    untrack(() => {
      play?.();
      play = null;
    });
  });

  function nameOf(n: PageNode): string {
    return n.broken ? '열 수 없는 페이지' : titleOf(n);
  }

  function toggle(n: PageNode): void {
    prefs.setUnfolded(n.id, !prefs.unfolded.has(n.id));
  }

  async function rename(n: PageNode): Promise<void> {
    open = null;
    renaming = n.id;
    draft = n.title;
    await tick();
    const input = list?.querySelector<HTMLInputElement>(`[data-node="${n.id}"] input`);
    input?.focus();
    input?.select();
  }

  function finish(save: boolean): void {
    const id = renaming;
    renaming = null;
    if (id === null) return;
    const n = pageActions.node(id);
    const title = draft.trim();
    if (save && n && title !== n.title) void pageActions.rename(id, title);
    void tick().then(() => list?.querySelector<HTMLElement>(`[data-node="${id}"] a`)?.focus());
  }

  function namekey(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if (e.key === 'Enter') {
      e.preventDefault();
      finish(true);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      finish(false);
    }
  }

  function pick(id: string, what: string): void {
    const el = list?.querySelector<HTMLElement>(`[data-node="${id}"] .face`);
    const n = pageActions.node(id);
    if (!n) return;
    if (what === 'rename') void rename(n);
    else if (what === 'icon' && el) open = { what: 'icon', id, el };
    else {
      open = null;
      away(() => void pageActions.remove(id));
    }
  }

  function add(n: PageNode): void {
    prefs.setUnfolded(n.id, true);
    away(() => void createPage(n.id));
  }

  function iconValue(n: PageNode): string | undefined {
    return emojiOf(n.icon) ?? undefined;
  }

  // 끌어 옮기기

  /** 이 페이지와 그 안쪽 */
  function within(id: string, inner: string): boolean {
    return library.trail(inner).some((p) => p.id === id);
  }

  function down(e: PointerEvent, n: PageNode): void {
    if (!drag || e.pointerType === 'pen' || e.button !== 0 || renaming === n.id) return;
    if ((e.target as Element).closest('button, input')) return;
    const touch = e.pointerType === 'touch';
    held = { id: n.id, x: e.clientX, y: e.clientY, pointer: e.pointerId, touch };
    at = { x: e.clientX, y: e.clientY };
    moved = false;
    clearTimeout(timer);
    if (touch) timer = setTimeout(() => held && begin(held.id), HOLD);
  }

  function begin(id: string): void {
    dragging = id;
    open = null;
    retarget();
    if (!held?.touch) return;
    navigator.vibrate?.(10);
    // 터치로 끄는 동안 목록이 굴러가지 않게 하고, 위아래 끝에서는 직접 굴린다
    window.addEventListener('touchmove', still, { passive: false });
    frame = requestAnimationFrame(roll);
  }

  function still(e: TouchEvent): void {
    e.preventDefault();
  }

  function roll(): void {
    frame = requestAnimationFrame(roll);
    const scroller = list ? scrollerOf(list) : null;
    const by = rollBy(at.y, scroller);
    if (by === 0 || !scroller) return;
    scroller.scrollBy(0, by);
    retarget();
  }

  function scrollerOf(el: HTMLElement): HTMLElement | null {
    for (let n = el.parentElement; n; n = n.parentElement) if (/auto|scroll/.test(getComputedStyle(n).overflowY)) return n;
    return null;
  }

  function move(e: PointerEvent): void {
    if (!held || e.pointerId !== held.pointer) return;
    at = { x: e.clientX, y: e.clientY };
    if (!dragging) {
      const far = Math.hypot(e.clientX - held.x, e.clientY - held.y);
      // 길게 누르기 전에 움직이면 목록을 굴리는 것이다
      if (held.touch) {
        if (far > WOBBLE) cancel();
        return;
      }
      if (far < SLOP) return;
      begin(held.id);
      list?.setPointerCapture(e.pointerId);
    }
    retarget();
  }

  /** 끄는 자리를 다시 잰다. 접힌 페이지 안에 넣으려고 머물면 펼친다 */
  function retarget(): void {
    target = aim(at.x, at.y);
    const t = target;
    const row = t?.where === 'in' ? rows.find((r) => r.node.id === t.id) : undefined;
    const id = row && row.node.children.length > 0 && !prefs.unfolded.has(row.node.id) ? row.node.id : null;
    if (id === lingerOn) return;
    clearTimeout(linger);
    lingerOn = id;
    if (id === null) return;
    linger = setTimeout(() => {
      lingerOn = null;
      if (!dragging) return;
      prefs.setUnfolded(id, true);
      void tick().then(() => dragging && retarget());
    }, LINGER);
  }

  function aim(x: number, y: number): typeof target {
    if (!list || !dragging) return null;
    const box = list.getBoundingClientRect();
    const el = document.elementFromPoint(Math.min(Math.max(x, box.left + 1), box.right - 1), y)?.closest<HTMLElement>('[data-node]');
    const id = el?.dataset.node;
    const row = rows.find((r) => r.node.id === id);
    if (!el || !row || !list.contains(el) || within(dragging, row.node.id)) return null;
    const r = el.getBoundingClientRect();
    const at = (y - r.top) / r.height;
    const where: Where = row.node.broken ? (at < 0.5 ? 'before' : 'after') : at < 0.28 ? 'before' : at > 0.72 ? 'after' : 'in';
    const deeper = where === 'after' && row.node.children.length > 0 && prefs.unfolded.has(row.node.id);
    const depth = where === 'in' || deeper ? row.depth + 1 : row.depth;
    return { id: row.node.id, where, top: (where === 'before' ? r.top : r.bottom) - box.top + list.scrollTop, left: 8 + depth * STEP };
  }

  function up(e: PointerEvent): void {
    if (!held || e.pointerId !== held.pointer) return;
    const id = dragging;
    const to = target;
    end();
    if (list?.hasPointerCapture(e.pointerId)) list.releasePointerCapture(e.pointerId);
    // 끈 뒤의 누름은 페이지를 열지 않는다. 시트가 링크를 먼저 받으므로 창에서 먼저 막는다
    if (id) {
      moved = true;
      window.addEventListener('click', swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener('click', swallow, { capture: true }), 600);
    }
    if (!id || !to) return;
    void place(id, to);
  }

  function end(): void {
    clearTimeout(timer);
    clearTimeout(linger);
    lingerOn = null;
    cancelAnimationFrame(frame);
    window.removeEventListener('touchmove', still);
    held = null;
    dragging = null;
    target = null;
  }

  function cancel(): void {
    end();
  }

  $effect(() => () => end());

  async function place(id: string, to: NonNullable<typeof target>): Promise<void> {
    const row = rows.find((r) => r.node.id === to.id);
    const me = rows.find((r) => r.node.id === id);
    if (!row || !me) return;
    let parent: string | null;
    let after: string | null | undefined;
    if (to.where === 'in') {
      parent = row.node.id;
      after = undefined;
      if (me.parent === parent && row.node.children.at(-1)?.id === id) return;
    } else if (to.where === 'after' && row.node.children.length > 0 && prefs.unfolded.has(row.node.id)) {
      parent = row.node.id;
      after = null;
    } else {
      parent = row.parent;
      const others = row.family.filter((n) => n.id !== id);
      const i = others.findIndex((n) => n.id === row.node.id);
      after = to.where === 'after' ? row.node.id : (others[i - 1]?.id ?? null);
    }
    if (parent === me.parent && after !== undefined) {
      const i = me.family.findIndex((n) => n.id === id);
      if ((me.family[i - 1]?.id ?? null) === after) return;
    }
    if (parent !== null) prefs.setUnfolded(parent, true);
    await pageActions.move(id, parent, after);
  }

  // 끈 뒤의 누름은 페이지를 열지 않는다
  function onclickcapture(e: MouseEvent): void {
    if (!moved) return;
    swallow(e);
  }

  function swallow(e: MouseEvent): void {
    moved = false;
    e.preventDefault();
    e.stopPropagation();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key === 'Escape' && dragging) {
      e.preventDefault();
      cancel();
    }
  }
</script>


{#snippet branch(nodes: readonly PageNode[], depth: number)}
  {#each nodes as n (n.id)}
    {@const kids = visible(n.children)}
    {@const unfolded = filtering ? kids.length > 0 : prefs.unfolded.has(n.id)}
    <div
      class="row"
      data-node={n.id}
      class:here={n.id === here}
      class:held={n.id === dragging}
      class:lifted={n.id === dragging && held?.touch === true}
      class:into={target?.id === n.id && target.where === 'in'}
      class:on={open?.id === n.id || renaming === n.id}
      class:context={filtering && !treeFilter.ids?.has(n.id)}
      style:padding-left="{4 + depth * STEP}px"
      onpointerdown={(e) => down(e, n)}
      role="presentation"
    >
      {#if filtering}
        <span class="fold" class:unfolded aria-hidden="true">{#if kids.length > 0}<Icon name="caret-right" size={14} />{/if}</span>
      {:else if n.children.length > 0}
        <button type="button" class="fold" class:unfolded tabindex="-1" aria-label={unfolded ? `${nameOf(n)} 접기` : `${nameOf(n)} 펼치기`} aria-expanded={unfolded} onclick={() => toggle(n)}><Icon name="caret-right" size={14} /></button>
      {:else}
        <span class="fold" aria-hidden="true"></span>
      {/if}
      <button type="button" class="face" tabindex="-1" aria-label="{nameOf(n)} 아이콘 바꾸기" disabled={n.broken} onclick={(e) => (open = open?.what === 'icon' && open.id === n.id ? null : { what: 'icon', id: n.id, el: e.currentTarget })}><Emoji of={iconOf(n)} size={18} /></button>
      {#if renaming === n.id}
        <input class="name" aria-label="페이지 이름" placeholder="제목 없음" maxlength="200" bind:value={draft} onkeydown={namekey} onblur={() => finish(true)} />
      {:else}
        <a class="name" href={href({ name: 'page', id: n.id })} aria-current={n.id === here ? 'page' : undefined} draggable="false">{nameOf(n)}</a>
      {/if}
      {#if !n.broken && renaming !== n.id}
        <span class="tools">
          <button type="button" aria-label="{nameOf(n)} 메뉴" onclick={(e) => (open = open?.what === 'menu' && open.id === n.id ? null : { what: 'menu', id: n.id, el: e.currentTarget })}><Icon name="dots-three" size={18} /></button>
          <button type="button" aria-label="{nameOf(n)} 안에 페이지 추가" onclick={() => add(n)}><Icon name="plus" size={16} /></button>
        </span>
      {/if}
    </div>
    {#if kids.length > 0 && unfolded}
      <div class="kids" transition:fold>{@render branch(kids, depth + 1)}</div>
    {/if}
  {/each}
{/snippet}

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="tree"
  class:dragging={dragging !== null}
  bind:this={list}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={cancel}
  onlostpointercapture={() => dragging && !held?.touch && cancel()}
  oncontextmenu={(e) => held?.touch && e.preventDefault()}
  {onclickcapture}
>
  {@render branch(visible(library.tree.nodes), 0)}
  {#if filtering}
    {#if treeFilter.ids && shown?.size === 0}<p class="empty">{treeFilter.failed ? '찾지 못했어요. 잠시 뒤 다시 해 보세요.' : '맞는 페이지가 없어요.'}</p>{/if}
  {:else if library.tree.nodes.length === 0 && library.state === 'ready'}<p class="empty">아직 페이지가 없어요.</p>{/if}
  {#if target && target.where !== 'in'}<div class="line" style:top="{target.top}px" style:left="{target.left}px"></div>{/if}
</div>

{#if open?.what === 'menu'}
  {@const id = open.id}
  <Popover label="페이지 메뉴" anchor={open.el} width={220} onclose={() => (open = null)}>
    <Menu
      label="페이지 메뉴"
      focus
      items={[
        { id: 'rename', label: '이름 바꾸기', icon: 'pencil-simple' },
        { id: 'icon', label: '아이콘 바꾸기', icon: 'smiley' },
        { id: 'remove', label: '지우기', icon: 'trash', danger: true },
      ]}
      onpick={(what) => pick(id, what)}
      onclose={() => (open = null)}
    />
  </Popover>
{:else if open?.what === 'icon'}
  {@const n = pageActions.node(open.id)}
  {#if n}
    <Popover label="페이지 아이콘" anchor={open.el} width={400} onclose={() => (open = null)}>
      <div class="pad"><IconPicker value={iconValue(n)} onpick={(i) => void pageActions.setIcon(n.id, i)} /></div>
    </Popover>
  {/if}
{/if}

<style>
  .tree, .kids { display: flex; flex-direction: column; gap: 1px; }
  .tree { position: relative; }
  .dragging { cursor: grabbing; user-select: none; -webkit-user-select: none; }
  .row { position: relative; display: flex; align-items: center; gap: 2px; min-height: 34px; padding-right: 4px; border-radius: var(--r); transition: background-color var(--t-fast) var(--ease), opacity var(--t-fast) var(--ease); }
  .here { background: var(--sel); }
  .here .name { color: var(--ink); font-weight: 600; }
  .held { opacity: 0.4; }
  /* 찾은 페이지의 자리를 알리려고 보이는 조상 */
  .context .name, .context .face { opacity: 0.55; }
  .lifted { opacity: 0.7; background: var(--raise); box-shadow: var(--shadow); transform: translateY(-2px); transition: transform var(--t-fast) var(--ease), box-shadow var(--t-fast) var(--ease), opacity var(--t-fast) var(--ease); }
  .into { background: var(--sel); box-shadow: inset 0 0 0 1.5px var(--acc); }
  .fold, .face, .tools button { display: grid; place-items: center; flex-shrink: 0; border-radius: var(--rc); color: var(--sub); transition: background-color var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .fold { width: 22px; height: 26px; }
  .fold :global(.ic) { transition: transform var(--t) var(--ease); }
  .unfolded :global(.ic) { transform: rotate(90deg); }
  .face { width: 28px; height: 28px; color: var(--ink); }
  .name { flex: 1; min-width: 0; padding: 6px 4px; color: var(--sub); font-size: var(--fs-menu); line-height: 1.35; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; border-radius: var(--rc); }
  input.name { min-height: 30px; padding: 0 6px; border: 1px solid var(--line); background: var(--raise); color: var(--ink); outline: none; }
  .tools { display: flex; gap: 1px; opacity: 0; transition: opacity var(--t-fast) var(--ease); }
  .tools button { width: 26px; height: 26px; }
  .row:focus-within .tools, .on .tools { opacity: 1; }
  .line { position: absolute; right: 4px; height: 2px; margin-top: -1px; border-radius: 1px; background: var(--acc); pointer-events: none; }
  .empty { padding: 8px 12px; color: var(--sub); font-size: var(--fs-menu); }
  .pad { padding: 6px; }
  @media (hover: hover) {
    .row:hover:not(.here) { background: color-mix(in srgb, var(--sel) 60%, transparent); }
    .row:hover .tools { opacity: 1; }
    .fold:hover, .face:hover:enabled, .tools button:hover { background: var(--sel); color: var(--ink); }
    .name:hover { color: var(--ink); }
    .dragging .row:hover { background: none; }
  }
  @media (hover: none) {
    .tools { opacity: 1; }
    .row { min-height: var(--tap); -webkit-touch-callout: none; -webkit-user-select: none; user-select: none; }
  }
  /* 모바일 시트의 트리는 손가락으로 누르기 쉽게 키운다 */
  @media (hover: none) and (max-width: 1023.98px) {
    .fold { width: 30px; height: 40px; }
    .face { width: 34px; height: 36px; }
    .tools button { width: 36px; height: 36px; }
  }
</style>
