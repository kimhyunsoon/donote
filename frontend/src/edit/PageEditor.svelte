<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { randomIcon, PAGE_ICONS, type PageIcon } from '../icons';
  import { ApiError } from '../lib/api';
  import { isWritten, newId, ownsDocument, type Shape } from '../lib/blocks';
  import { WRITE_ITEMS } from '../lib/block-menu';
  import { filterItems } from '../lib/menu';
  import { iconOf, numbersOf, titleOf, type Block, type PageName } from '../lib/page';
  import { lengthOf, splice, textOf } from '../lib/pieces';
  import { confirm } from '../stores/confirm.svelte';
  import type { Editor, Target } from '../stores/editor.svelte';
  import { library } from '../stores/library.svelte';
  import { network } from '../stores/network.svelte';
  import { pages } from '../stores/pages.svelte';
  import { router } from '../stores/route.svelte';
  import { toast } from '../stores/toast.svelte';
  import BlockMenu from '../ui/BlockMenu.svelte';
  import Button from '../ui/Button.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';
  import Icon from '../ui/Icon.svelte';
  import IconPicker from '../ui/IconPicker.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import BlockEdit from './BlockEdit.svelte';
  import * as dom from './dom';
  import { dragBlock, type Drop } from './drag';
  import Line from './Line.svelte';
  import PagePicker from './PagePicker.svelte';
  import Referenced from './Referenced.svelte';

  let { editor }: { editor: Editor } = $props();

  interface Slash {
    id: string;
    /** '/' 의 자리 */
    at: number;
    query: string;
  }

  const SHAPES: Record<string, Shape> = {
    text: { t: 'text' },
    heading1: { t: 'heading', level: 1 },
    heading2: { t: 'heading', level: 2 },
    heading3: { t: 'heading', level: 3 },
    check: { t: 'check', on: false },
    bullet: { t: 'bullet' },
  };

  let rows: Record<string, BlockEdit | undefined> = $state({});
  let title: Line | undefined = $state();
  let body: HTMLElement | undefined = $state();
  let iconEl: HTMLElement | undefined = $state();
  let moreEl: HTMLElement | undefined = $state();
  let menu: Menu | undefined = $state();

  let current = $state<string | null>(null);
  let slash = $state.raw<Slash | null>(null);
  let open = $state.raw<{ what: 'icon' | 'more' } | { what: 'block' | 'send'; id: string } | { what: 'ref'; id: string; at: number } | null>(null);
  let drop = $state.raw<Drop | null>(null);
  let referenced = $state.raw<PageName[] | null>(null);
  let dragged = false;

  const numbers = $derived(numbersOf(editor.blocks));
  const items = $derived(slash ? filterItems(WRITE_ITEMS, slash.query) : []);
  const titlePieces = $derived(editor.title === '' ? [] : [editor.title]);

  onMount(() => {
    if (pages.fresh !== editor.id) return;
    pages.fresh = null;
    title?.focus(-1);
  });

  // 연결이 끊겨 덮였다가 돌아오면 쓰던 자리로 돌아간다
  let covered = false;
  $effect(() => {
    const down = network.down;
    untrack(() => {
      if (covered && !down && editor.caret && document.activeElement === document.body) void go(editor.caret);
      covered = down;
    });
  });

  async function go(to: Target): Promise<void> {
    if (to === null) return;
    await tick();
    if (to === 'title') title?.focus(-1);
    else rows[to.id]?.focus(to.at);
  }

  function failed(e: unknown): void {
    if (!(e instanceof ApiError)) throw e;
    if (e.code === 'referenced') referenced = (e.body.pages as PageName[] | undefined) ?? [];
    else toast.show(e.status === 409 ? '그사이 바뀌었어요. 다시 해 주세요' : e.message);
  }

  // 옮겨 다니기

  function neighbor(id: string, by: -1 | 1): Block | undefined {
    const i = editor.blocks.findIndex((b) => b.id === id);
    return i < 0 ? undefined : editor.blocks[i + by];
  }

  /** x 가 있으면 그 가로 자리에 가장 가까운 글자로 */
  function enterBlock(b: Block | undefined, by: -1 | 1, x?: number): void {
    if (!b) {
      if (by < 0) title?.focus(-1);
      return;
    }
    const el = rows[b.id]?.element()?.querySelector<HTMLElement>('.line');
    if (x === undefined || !el || !isWritten(b)) rows[b.id]?.focus(by < 0 ? -1 : 0);
    else rows[b.id]?.focus(dom.offsetNear(el, x, by < 0 ? 'bottom' : 'top'));
  }

  function step(id: string, by: -1 | 1, at: number): void {
    editor.step(id, by);
    void go({ id, at });
  }

  function isUndo(e: KeyboardEvent): boolean {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return false;
    const key = e.key.toLowerCase();
    const redo = key === 'y' || (key === 'z' && e.shiftKey);
    if (!redo && key !== 'z') return false;
    e.preventDefault();
    slash = null;
    void go(redo ? editor.redo() : editor.undo());
    return true;
  }

  function onkey(b: Block, e: KeyboardEvent, at: dom.Span): void {
    if (slash && menu?.handleKey(e)) return;
    if (isUndo(e) || !isWritten(b)) return;
    const plain = !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey;
    const caret = at.from === at.to;
    const end = lengthOf(b.c);
    const el = rows[b.id]?.element()?.querySelector<HTMLElement>('.line');
    const up = e.key === 'ArrowUp';
    const done = (run: () => void): void => {
      e.preventDefault();
      run();
    };
    if (up || e.key === 'ArrowDown') {
      const by = up ? -1 : 1;
      if (e.altKey && !e.shiftKey && !e.ctrlKey) done(() => step(b.id, by, at.to));
      else if (plain && caret && el && dom.atEdge(el, at.to, up ? 'top' : 'bottom')) {
        const next = neighbor(b.id, by);
        if (up || next) done(() => enterBlock(next, by, dom.rectAt(el, at.to).left));
      }
    } else if (e.key === 'Escape') {
      done(() => rows[b.id]?.focusGrip());
    } else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
    } else if (!plain || !caret) {
      return;
    } else if (e.key === 'ArrowLeft' && at.to === 0) {
      done(() => enterBlock(neighbor(b.id, -1), -1));
    } else if (e.key === 'ArrowRight' && at.to === end) {
      done(() => enterBlock(neighbor(b.id, 1), 1));
    } else if (e.key === 'Backspace' && at.to === 0) {
      done(() => void go(editor.back(b.id)));
    } else if (e.key === 'Delete' && at.to === end) {
      done(() => void go(editor.forward(b.id)));
    }
  }

  function onblockkey(b: Block, e: KeyboardEvent, where: 'block' | 'grip'): void {
    if (e.isComposing || isUndo(e) || e.ctrlKey || e.metaKey || e.shiftKey) return;
    const by = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (by !== 0 && e.altKey) {
      editor.step(b.id, by);
      void tick().then(() => (where === 'grip' ? rows[b.id]?.focusGrip() : rows[b.id]?.focus(0)));
    } else if (by !== 0) {
      const next = neighbor(b.id, by);
      if (where === 'block') enterBlock(next, by);
      else if (next) rows[next.id]?.focusGrip();
    } else if (e.key === 'Escape') {
      if (where === 'block') rows[b.id]?.focusGrip();
      else rows[b.id]?.focus(-1);
    } else if (e.key === 'Backspace' || e.key === 'Delete') {
      void remove(b);
    } else if (where === 'block' && e.key === 'Enter') {
      void go(editor.blankAfter(b.id));
    } else if (where === 'block' && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      const side = e.key === 'ArrowLeft' ? -1 : 1;
      enterBlock(neighbor(b.id, side), side);
    } else {
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  // 쓰기

  function ontyped(b: Block, at: number): void {
    const now = editor.get(b.id);
    if (!isWritten(now)) return;
    const text = textOf(now.c);
    if (text[at - 1] === '/' && (at === 1 || /\s/.test(text[at - 2] ?? ''))) {
      slash = { id: b.id, at: at - 1, query: '' };
      return;
    }
    if (now.t !== 'text') return;
    const head = text.slice(0, at);
    if (/^-\s$/.test(head)) void go(editor.convertFrom(b.id, at, { t: 'bullet' }));
    else if (/^1\.\s$/.test(head)) void go(editor.convertFrom(b.id, at, { t: 'number' }));
  }

  function onmoved(b: Block, at: number): void {
    editor.caret = { id: b.id, at };
    if (!slash || slash.id !== b.id) return;
    const now = editor.get(b.id);
    const typed = isWritten(now) ? textOf(now.c).slice(slash.at, at) : '';
    const query = typed.slice(1);
    const lost = !typed.startsWith('/') || query.includes('\n') || query.startsWith(' ');
    // 찾는 것이 없는데 계속 쓰면 그냥 글이다
    if (lost || (query.endsWith(' ') && filterItems(WRITE_ITEMS, query).length === 0)) slash = null;
    else if (query !== slash.query) slash = { ...slash, query };
  }

  function pickSlash(what: string): void {
    const s = slash;
    const b = s && editor.get(s.id);
    slash = null;
    if (!s || !isWritten(b)) return;
    editor.write(b.id, splice(b.c, s.at, s.at + 1 + s.query.length));
    const shape = SHAPES[what];
    if (shape) {
      editor.convert(b.id, shape);
      void go({ id: b.id, at: s.at });
    } else if (what === 'pageref') open = { what: 'ref', id: b.id, at: s.at };
    else if (what === 'page') void addPage(b.id);
  }

  async function addPage(after: string): Promise<void> {
    const name: PageName = { id: newId('p'), title: '', icon: randomIcon() };
    editor.addChild(after, name);
    await editor.flush();
    if (!editor.born(name.id)) {
      toast.show('페이지를 아직 만들지 못했어요');
      return;
    }
    pages.fresh = name.id;
    void library.load();
    router.go({ name: 'page', id: name.id });
  }

  function pickRef(page: PageName): void {
    const o = open;
    open = null;
    if (o?.what === 'ref') void go(editor.addRef(o.id, o.at, page));
  }

  function closeRef(): void {
    const o = open;
    open = null;
    if (o?.what === 'ref') void go({ id: o.id, at: o.at });
  }

  function enterTitle(at: dom.Span): void {
    const rest = editor.title.slice(at.to).trim();
    const tail = editor.title.slice(at.to) !== '';
    if (tail) {
      editor.setTitle(editor.title.slice(0, at.from));
      const to = editor.insert(null, { id: newId('b'), rev: '', t: 'text', c: rest === '' ? [] : [rest] });
      void go(to);
    } else void go(editor.blankAfter(null));
  }

  function titleKey(e: KeyboardEvent, at: dom.Span): void {
    if (isUndo(e) || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey || at.from !== at.to) return;
    const el = iconEl?.closest('article')?.querySelector<HTMLElement>('h1 .line');
    const first = editor.blocks[0];
    if (!el || !first) return;
    if (e.key === 'ArrowDown' && dom.atEdge(el, at.to, 'bottom')) {
      e.preventDefault();
      enterBlock(first, 1, dom.rectAt(el, at.to).left);
    } else if (e.key === 'ArrowRight' && at.to === editor.title.length) {
      e.preventDefault();
      enterBlock(first, 1);
    }
  }

  // 블럭 메뉴

  function pickBlock(id: string, what: string): void {
    const b = editor.get(id);
    if (what === 'up' || what === 'down') {
      editor.step(id, what === 'up' ? -1 : 1);
      return;
    }
    open = null;
    if (!b) return;
    if (what === 'remove') void remove(b);
    else if (editor.conflicts.has(id)) toast.show('어느 글을 쓸지 먼저 골라 주세요');
    else if (what === 'move') open = { what: 'send', id };
  }

  function inside(id: string): number {
    const count = (list: typeof library.tree.nodes): number => list.reduce((n, p) => n + 1 + count(p.children), 0);
    return count(library.trail(id).at(-1)?.children ?? []);
  }

  async function askPage(id: string, name: string): Promise<boolean> {
    const n = inside(id);
    const detail = n > 0 ? `${name} 과 안쪽 페이지 ${n}개가 함께 지워져요.` : `${name} 의 내용이 모두 지워져요.`;
    return confirm.ask({ title: '이 페이지를 지울까요', detail, action: '지우기', danger: true });
  }

  async function remove(b: Block): Promise<void> {
    if (!ownsDocument(b)) {
      void go(editor.remove(b.id));
      return;
    }
    let yes: boolean;
    if (b.t === 'page') yes = await askPage(b.page, titleOf(editor.page.pages[b.page] ?? { title: '' }));
    else yes = await confirm.ask({ title: '이 표를 지울까요', detail: '표의 모든 행이 함께 지워져요.', action: '지우기', danger: true });
    if (!yes) {
      void go({ id: b.id, at: 0 });
      return;
    }
    try {
      if (!(await editor.destroy(b.id))) toast.show('아직 저장하지 못한 글이 있어요. 저장한 뒤 다시 해 주세요');
      else if (b.t === 'page') pages.drop(b.page);
    } catch (e) {
      failed(e);
      void editor.refresh().catch(() => undefined);
    }
  }

  async function removePage(): Promise<void> {
    open = null;
    const up = editor.page.path.at(-1);
    if (!(await askPage(editor.id, titleOf(editor)))) return;
    try {
      await pages.destroy(editor.id);
      router.go(up ? { name: 'page', id: up.id } : { name: 'home' });
      toast.show('페이지를 지웠어요');
    } catch (e) {
      failed(e);
    }
  }

  async function send(id: string, to: PageName): Promise<void> {
    open = null;
    try {
      if (!(await editor.send(id, to.id))) toast.show('아직 저장하지 못한 글이 있어요. 저장한 뒤 다시 해 주세요');
      else toast.show(`${titleOf(to)} 로 옮겼어요`, 5000, { label: '열기', run: () => router.go({ name: 'page', id: to.id }) });
    } catch (e) {
      failed(e);
      void editor.refresh().catch(() => undefined);
    }
  }

  // 끌어 옮기기

  function ongrip(b: Block, e: PointerEvent): void {
    if (e.button !== 0 || !body) return;
    dragged = false;
    dragBlock(e, body, b.id, {
      onmove: (d) => {
        dragged = true;
        drop = d;
      },
      onend: (after) => {
        drop = null;
        if (after !== undefined) editor.place(b.id, after);
      },
    });
  }

  function onclick(e: MouseEvent): void {
    const grip = (e.target as Element).closest?.('.grip');
    const id = grip?.closest<HTMLElement>('[data-block]')?.dataset.block;
    if (!id) return;
    // 끌고 난 뒤의 누름은 메뉴를 열지 않는다
    if (!dragged) open = open?.what === 'block' && open.id === id ? null : { what: 'block', id };
    dragged = false;
  }

  function gripOf(id: string): HTMLElement | undefined {
    return rows[id]?.element()?.querySelector<HTMLElement>('.grip') ?? undefined;
  }

  const icon = $derived(editor.icon !== null && Object.hasOwn(PAGE_ICONS, editor.icon) ? (editor.icon as PageIcon) : undefined);
</script>

<article>
  <div class="top">
    <button type="button" class="icon" aria-label="아이콘 바꾸기" bind:this={iconEl} onclick={() => (open = open?.what === 'icon' ? null : { what: 'icon' })}><Icon name={iconOf(editor)} size={56} /></button>
    <span bind:this={moreEl}><Button variant="ghost" icon="dots-three" aria-label="페이지 메뉴" onclick={() => (open = open?.what === 'more' ? null : { what: 'more' })} /></span>
  </div>
  <h1 class="disp">
    <Line
      bind:this={title}
      page={editor.page}
      pieces={titlePieces}
      breaks={false}
      label="제목"
      placeholder="제목 없음"
      onchange={(c) => editor.setTitle(textOf(c))}
      onkey={titleKey}
      onenter={enterTitle}
      onfocus={() => (current = null)}
    />
  </h1>
  {#if editor.titleConflict !== null}
    <div class="clash"><ConflictChoice mine={editor.title} saved={editor.titleConflict} savedAt={editor.page.at} onpick={(w) => editor.resolveTitle(w)} /></div>
  {/if}
  <!-- 손잡이의 누름을 한곳에서 받는다. 키보드는 손잡이 버튼이 맡는다 -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="body" role="presentation" bind:this={body} {onclick}>
    {#each editor.blocks as b, i (b.id)}
      <BlockEdit
        bind:this={rows[b.id]}
        page={editor.page}
        block={b}
        number={numbers[i] ?? 0}
        conflict={editor.conflicts.get(b.id)}
        current={current === b.id}
        moving={drop?.id === b.id}
        onwrite={(c) => editor.write(b.id, c)}
        oncheck={() => editor.toggle(b.id)}
        onkey={(e, at) => onkey(b, e, at)}
        onenter={(at) => void go(editor.enter(b.id, at))}
        ontyped={(at) => ontyped(b, at)}
        onmoved={(at) => onmoved(b, at)}
        onpaste={(text, at) => void go(editor.paste(b.id, text, at))}
        onfocus={() => {
          current = b.id;
          if (slash && slash.id !== b.id) slash = null;
        }}
        onblockkey={(e, where) => onblockkey(b, e, where)}
        ongrip={(e) => ongrip(b, e)}
        onresolve={(w) => void go(editor.resolve(b.id, w))}
      />
    {/each}
    {#if drop}<div class="drop" style:top="{drop.y}px"></div>{/if}
  </div>
  <button type="button" class="rest" tabindex="-1" aria-label="아래에 이어서 쓰기" onclick={() => void go(editor.blankAfter(editor.blocks.at(-1)?.id ?? null))}></button>
</article>

{#if slash && rows[slash.id]?.element()}
  <Popover label="블럭 종류" anchor={rows[slash.id]?.element() as HTMLElement} focus={false} width={300} onclose={() => (slash = null)}>
    <Menu bind:this={menu} label="블럭 종류" {items} empty="찾는 것이 없어요" onpick={pickSlash} onclose={() => (slash = null)} />
  </Popover>
{:else if open?.what === 'icon' && iconEl}
  <Popover label="페이지 아이콘" anchor={iconEl} width={400} onclose={() => (open = null)}>
    <div class="pad"><IconPicker value={icon} onpick={(i) => editor.setIcon(i)} /></div>
  </Popover>
{:else if open?.what === 'more' && moreEl}
  <Popover label="페이지 메뉴" anchor={moreEl} width={220} onclose={() => (open = null)}>
    <Menu label="페이지 메뉴" focus items={[{ id: 'remove', label: '페이지 지우기', icon: 'trash', danger: true }]} onpick={() => void removePage()} onclose={() => (open = null)} />
  </Popover>
{:else if open?.what === 'block' && gripOf(open.id)}
  {@const id = open.id}
  {#key id}
    <Popover label="블럭 메뉴" anchor={gripOf(id) as HTMLElement} width={280} onclose={() => (open = null)}>
      <BlockMenu focus onpick={(what) => pickBlock(id, what)} onclose={() => (open = null)} />
    </Popover>
  {/key}
{:else if open?.what === 'send' && rows[open.id]?.element()}
  {@const id = open.id}
  {@const b = editor.get(id)}
  <PagePicker label="옮길 페이지" anchor={rows[id]?.element() as HTMLElement} except={editor.id} without={b?.t === 'page' ? b.page : undefined} onpick={(p) => void send(id, p)} onclose={() => (open = null)} />
{:else if open?.what === 'ref' && rows[open.id]?.element()}
  <PagePicker label="참조할 페이지" anchor={rows[open.id]?.element() as HTMLElement} except={editor.id} onpick={pickRef} onclose={closeRef} />
{/if}

{#if referenced}<Referenced list={referenced} onclosed={() => (referenced = null)} />{/if}

<style>
  .top { display: flex; align-items: flex-end; justify-content: space-between; }
  .icon { border-radius: var(--r2); }
  @media (hover: hover) {
    .icon:hover { background: var(--sel); }
  }
  h1 { margin-top: 10px; font-size: var(--fs-title); }
  h1 :global(.line) { min-height: 1.3em; }
  .clash { margin-top: 14px; }
  .body { position: relative; z-index: 0; margin-top: 26px; font-size: var(--fs-body); }
  .drop { position: absolute; left: 0; right: 0; height: 3px; margin-top: -1.5px; border-radius: 2px; background: var(--acc); pointer-events: none; }
  .rest { display: block; width: 100%; min-height: 34vh; cursor: text; }
  .rest:focus-visible { outline: none; }
  .pad { padding: 6px; }
</style>
