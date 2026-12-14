<script lang="ts">
  import { flushSync, tick, untrack } from 'svelte';
  import { emojiOf, randomEmoji } from '../icons/emoji';
  import { newId } from '../lib/blocks';
  import { CELL_ITEMS } from '../lib/block-menu';
  import { type StoredFile } from '../lib/files';
  import { incoming, sortOut, type Incoming } from '../lib/incoming';
  import { filterItems, type MenuItem } from '../lib/menu';
  import { kindOf, kindsIn, labelOf, money, numberOf, piecesOf, type CellValue, type Column, type PageName, type Piece } from '../lib/page';
  import { clean, follow, lengthOf, slice, splice, textOf } from '../lib/pieces';
  import type { CellAt } from '../lib/table';
  import { plainCell } from '../lib/table-view';
  import { dateLabel } from '../lib/dates';
  import { pickFiles } from '../lib/upload';
  import CellView from '../parts/CellView.svelte';
  import type { Editor } from '../stores/editor.svelte';
  import { emoji } from '../stores/emoji.svelte';
  import { library } from '../stores/library.svelte';
  import { pages as pageState } from '../stores/pages.svelte';
  import { router } from '../stores/route.svelte';
  import { toast } from '../stores/toast.svelte';
  import { users } from '../stores/users.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import IconGrid from '../ui/IconGrid.svelte';
  import DateTimePicker from '../ui/DateTimePicker.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import ReminderMenu from '../ui/ReminderMenu.svelte';
  import * as dom from './dom';
  import FilePicker from './FilePicker.svelte';
  import KindList from './KindList.svelte';
  import KindPicker from './KindPicker.svelte';
  import Line from './Line.svelte';
  import PagePicker from './PagePicker.svelte';

  interface Props {
    editor: Editor;
    /** 표 블럭 */
    block: string;
    table: string;
    row: string;
    col: Column;
    value: CellValue | undefined;
    tag: 'td' | 'div';
    tabindex: number;
    /** 다른 곳과 어긋나 고를 것이 있는 칸 */
    clashed: boolean;
    /** 칸을 고른 채 누른 키 가운데 칸이 쓰지 않은 것 */
    onkey?: (e: KeyboardEvent) => void;
    /** 고친 뒤 옮겨 갈 곳. 쓰지 않으면 그 칸에 남는다 */
    onmove?: (to: 'down' | 'next' | 'prev') => void;
    /** 고치기 시작하거나 끝났다. stay 면 그 칸에 그대로 선다 */
    onediting?: (on: boolean, stay: boolean) => void;
    onfocus?: () => void;
    /** 되돌리는 키면 true */
    onundo: (e: KeyboardEvent) => boolean;
    /** 고치는 글의 끝에서 누른 화살표. x 는 위아래로 갈 때 커서의 가로 자리. 옮겨 갔으면 true */
    onarrow?: (dx: number, dy: number, x: number | null) => boolean;
  }
  let { editor, block, table, row, col, value, tag, tabindex, clashed, onkey, onmove, onediting, onfocus, onundo, onarrow }: Props = $props();

  const at = $derived<CellAt>({ table, row, col: col.id });
  const label = $derived(labelOf(col));
  const pieces = $derived(piecesOf(value));

  let root: HTMLElement | undefined = $state();
  let line: Line | undefined = $state();
  let lineEl: HTMLElement | undefined = $state();
  let input: HTMLInputElement | undefined = $state();

  let editing = $state(false);
  let open = $state.raw<{ what: 'kind' | 'kinds' | 'date' } | { what: 'ref' | 'file' | 'remind'; at: number; text: string } | { what: 'when'; at: number; text: string; el: HTMLElement } | null>(null);
  let slash = $state.raw<{ mark: '/' | '@' | ':'; at: number; query: string } | null>(null);
  let menu: Menu | undefined = $state();
  let iconGrid: IconGrid | undefined = $state();
  let draft = $state('');
  let over = $state(false);
  let caret = 0;
  let before: CellValue | undefined;

  const names = $derived(users.list.map((u): MenuItem => ({ id: String(u.id), label: u.name, ...(emojiOf(u.emoji) ? { emoji: u.emoji } : { icon: 'user' }) })));
  const items = $derived(slash && slash.mark !== ':' ? filterItems(slash.mark === '/' ? CELL_ITEMS : names, slash.query) : []);
  const icons = $derived(slash?.mark === ':' ? emoji.find(slash.query) : []);
  const busy = $derived(editing || open !== null);

  // 고치는 동안 표가 칸의 자리를 붙들어 둔다. 화면을 그리는 중에 행을 다시 바꾸지 않게 그린 뒤에 알린다
  let told = false;
  let stay = false;
  function tell(on: boolean): void {
    if (on === told) return;
    told = on;
    const keep = stay || (root?.contains(document.activeElement) ?? false);
    stay = false;
    queueMicrotask(() => onediting?.(on, keep));
  }
  $effect(() => tell(busy));
  $effect(() => () => {
    tell(false);
    quiet();
  });

  // 어긋난 것을 고르기 전에는 고칠 수 없다
  $effect(() => {
    if (clashed && untrack(() => editing)) stop();
  });

  function quiet(): void {
    const w = editor.writingCell;
    if (w && w.table === table && w.row === row && w.col === col.id) editor.writingCell = null;
  }

  export function focus(): void {
    root?.focus({ preventScroll: true });
    root?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  export function element(): HTMLElement | undefined {
    return root;
  }

  /** 이어서 쓸 칸이면 바로 고친다 */
  export function enter(): void {
    focus();
    if (col.t === 'content' || col.t === 'money') edit();
  }

  /** 화살표로 들어온 칸. 글 칸이면 커서를 들어온 쪽에 두고 고친다 */
  export function arrive(dx: number, dy: number, x: number | null): void {
    if (clashed || (col.t !== 'content' && col.t !== 'money')) return focus();
    focus();
    edit();
    if (col.t === 'money') {
      const end = input?.value.length ?? 0;
      input?.setSelectionRange(dx < 0 ? end : 0, dx < 0 ? end : 0);
    } else if (lineEl) {
      const at = dx > 0 ? 0 : dx < 0 ? -1 : x === null ? -1 : dom.offsetNear(lineEl, x, dy > 0 ? 'top' : 'bottom');
      line?.focus(at);
    }
  }

  /** 글의 끝에서 누른 화살표면 옆 칸으로 보낸다 */
  function edge(e: KeyboardEvent, from: number, to: number, end: number, el: HTMLElement | null): boolean {
    if (!onarrow || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey || from !== to) return false;
    let dx = 0;
    let dy = 0;
    if (e.key === 'ArrowLeft' && to === 0) dx = -1;
    else if (e.key === 'ArrowRight' && to === end) dx = 1;
    else if (e.key === 'ArrowUp' && (!el || dom.atEdge(el, to, 'top'))) dy = -1;
    else if (e.key === 'ArrowDown' && (!el || dom.atEdge(el, to, 'bottom'))) dy = 1;
    else return false;
    const x = el && dy !== 0 ? dom.rectAt(el, to).left : null;
    if (!onarrow(dx, dy, x)) return false;
    e.preventDefault();
    e.stopPropagation();
    return true;
  }

  function toggle(): void {
    if (!clashed) editor.setCell(at, value !== true);
  }

  /** 누른 자리의 글자 앞. 모르면 끝 */
  function offsetAt(x: number, y: number): number {
    const d = document as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null };
    const p = d.caretPositionFromPoint?.(x, y);
    const r = p ? null : document.caretRangeFromPoint?.(x, y);
    const node = p?.offsetNode ?? r?.startContainer;
    if (!lineEl || !node || !lineEl.contains(node)) return -1;
    return dom.offsetOf(lineEl, node, p?.offset ?? r?.startOffset ?? 0);
  }

  export function edit(point?: { x: number; y: number }, typed = false): void {
    if (busy) return;
    if (clashed) {
      // 고를 상자가 멀리 있을 수 있다
      root?.closest('[data-block]')?.querySelector('section')?.scrollIntoView({ block: 'center' });
      return;
    }
    before = value;
    if (col.t === 'check') return toggle();
    if (col.t === 'kind' || col.t === 'datetime') {
      root?.focus({ preventScroll: true });
      open = { what: col.t === 'kind' ? 'kind' : 'date' };
      return;
    }
    draft = typed || typeof value !== 'number' ? '' : String(value);
    editing = true;
    flushSync();
    if (col.t === 'money') {
      input?.focus({ preventScroll: true });
      if (!typed) input?.select();
    } else line?.focus(point ? offsetAt(point.x, point.y) : -1);
  }

  function stop(refocus = false): void {
    if (!editing) return;
    const inside = root?.contains(document.activeElement) ?? false;
    editing = false;
    slash = null;
    quiet();
    stay = refocus || inside;
    if (stay) void tick().then(() => document.activeElement === document.body && focus());
  }

  // 초점이 빠져도 고르는 창이 떠 있으면 이어서 고친다
  function left(): void {
    queueMicrotask(() => {
      if (editing && open === null && slash === null && !root?.contains(document.activeElement)) stop();
    });
  }

  function done(to: 'down' | 'next' | 'prev' | 'here'): void {
    stop(true);
    if (to !== 'here') void tick().then(() => onmove?.(to));
  }

  // 글 칸

  function textNow(): string {
    return textOf(lineEl ? dom.read(lineEl) : pieces);
  }

  function ontyped(n: number): void {
    const text = textNow();
    const mark = text[n - 1];
    if ((mark !== '/' && mark !== '@' && mark !== ':') || (n > 1 && !/\s/.test(text[n - 2] ?? ''))) return;
    slash = { mark, at: n - 1, query: '' };
    if (mark === '@') void users.load();
    if (mark === ':') void emoji.load();
  }

  function onmoved(n: number): void {
    caret = n;
    if (!slash) return;
    const typed = textNow().slice(slash.at, n);
    const query = typed.slice(1);
    const all = slash.mark === '/' ? CELL_ITEMS : names;
    const lost = !typed.startsWith(slash.mark) || query.includes('\n') || query.startsWith(' ') || (slash.mark === ':' && query.includes(' '));
    if (lost || (slash.mark !== ':' && query.endsWith(' ') && filterItems(all, query).length === 0)) slash = null;
    else if (query !== slash.query) slash = { ...slash, query };
  }

  function onlinekey(e: KeyboardEvent, at: dom.Span): void {
    if (!slash && lineEl && edge(e, at.from, at.to, textOf(dom.read(lineEl)).length, lineEl)) return;
    if (slash?.mark === ':' && (iconGrid?.handleKey(e) || e.key === 'Escape')) {
      // 아이콘 고르기가 쓴 키다. Esc 는 고르기만 닫는다
      if (e.key === 'Escape') {
        e.preventDefault();
        slash = null;
      }
    } else if (slash && slash.mark !== ':' && menu?.handleKey(e)) {
      // 메뉴가 쓴 키다
    } else if (!onundo(e)) {
      if (e.key === 'Escape') done('here');
      else if (e.key === 'Tab' && onmove) done(e.shiftKey ? 'prev' : 'next');
      else if (e.key !== 'Enter' || !(e.ctrlKey || e.metaKey)) return;
      e.preventDefault();
    }
    e.stopPropagation();
  }

  function pickSlash(what: string): void {
    const s = slash;
    slash = null;
    if (!s) return;
    if (s.mark === '@') return mention(s, what);
    const rest = splice(pieces, s.at, s.at + 1 + s.query.length);
    editor.setCell(at, rest, true);
    if (what === 'page') void addPage(s.at);
    else if (what === 'upload') void choose(s.at);
    else open = { what: what === 'pageref' ? 'ref' : what === 'remind' ? 'remind' : 'file', at: s.at, text: textOf(rest) };
  }

  function pickIcon(name: string): void {
    const s = slash;
    slash = null;
    if (!s) return;
    editor.setCell(at, splice(pieces, s.at, s.at + 1 + s.query.length, [{ icon: name }]), true);
    void resume(s.at + 1);
  }

  /** 이 칸이 가진 새 페이지를 만들고 연다 */
  async function addPage(n: number): Promise<void> {
    const name: PageName = { id: newId('p'), title: '', icon: randomEmoji() };
    editor.addCellChild(at, n, name);
    stop();
    await editor.flush();
    if (!editor.born(name.id)) {
      toast.show('페이지를 아직 만들지 못했어요.');
      return;
    }
    pageState.fresh = name.id;
    void library.load();
    router.go({ name: 'page', id: name.id });
  }

  function mention(s: { at: number; query: string }, what: string): void {
    const u = users.list.find((x) => String(x.id) === what);
    if (!u) return;
    editor.knowUser(u.id, u.name);
    editor.setCell(at, splice(pieces, s.at, s.at + 1 + s.query.length, [{ user: u.id }, ' ']), true);
    void resume(s.at + 2);
  }

  function remindOf(n: number): string | undefined {
    const [p] = slice(pieces, n, n + 1);
    return p !== undefined && typeof p !== 'string' && 'remind' in p ? p.remind : undefined;
  }

  function pickRemind(when: string | null): void {
    const o = open;
    open = null;
    if (o?.what === 'remind' && when !== null) void resume(editor.addCellRemind(at, placeOf(o), when));
    else if (o?.what === 'when') void resume(editor.setCellRemind(at, placeOf(o), when));
  }

  /** 고르는 동안 다른 곳에서 글이 바뀔 수 있다 */
  function placeOf(o: { at: number; text: string }): number {
    return follow(o.text, textOf(pieces), o.at);
  }

  async function resume(n: number): Promise<void> {
    await tick();
    if (!editing) edit();
    line?.focus(n);
  }

  async function choose(n: number): Promise<void> {
    const from = { at: n, text: textNow() };
    const files = take({ files: await pickFiles(), folders: [] });
    const to = placeOf(from);
    void resume(files.length > 0 ? editor.attachCell(at, to, files) : to);
  }

  function pickRef(page: PageName): void {
    const o = open;
    open = null;
    if (o?.what === 'ref') void resume(editor.addCellRef(at, placeOf(o), page));
  }

  function pickFile(file: StoredFile): void {
    const o = open;
    open = null;
    if (o?.what === 'file') void resume(editor.addCellFile(at, placeOf(o), file));
  }

  function closePicker(): void {
    const o = open;
    open = null;
    if (o && 'at' in o) void resume(placeOf(o));
  }

  /** 올릴 수 있는 것. 나머지는 까닭을 알린다 */
  function take(got: Incoming): File[] {
    const { files, why } = sortOut(got);
    if (why !== '') toast.show(why, 6000);
    return editor.state === 'gone' || clashed ? [] : files;
  }

  function addFiles(got: Incoming, n: number): void {
    const files = take(got);
    if (files.length === 0) return;
    const to = editor.attachCell(at, n, files);
    if (editing) void resume(to);
  }

  // 숫자

  function oninput(): void {
    // 빼기는 맨 앞에, 소수점은 하나만 둔다
    draft = draft.replace(/[^\d,.-]/g, '').replace(/(?!^)-/g, '').replace(/^([^.]*\.)(.*)$/, (_, a: string, b: string) => a + b.replaceAll('.', ''));
    const n = numberOf(draft);
    if (n !== undefined || ['', '-', '.', '-.'].includes(draft)) editor.setCell(at, n, true);
  }

  // 되돌리거나 다른 곳에서 바뀐 값
  $effect(() => {
    const now = value;
    untrack(() => {
      if (editing && col.t === 'money' && numberOf(draft) !== now) draft = typeof now === 'number' ? String(now) : '';
    });
  });

  function oninputkey(e: KeyboardEvent): void {
    if (e.isComposing) return;
    if (input && edge(e, input.selectionStart ?? 0, input.selectionEnd ?? 0, input.value.length, null)) return;
    if (!onundo(e)) {
      if (e.key === 'Enter' && !e.ctrlKey && !e.metaKey) done('down');
      else if (e.key === 'Tab' && onmove) done(e.shiftKey ? 'prev' : 'next');
      else if (e.key === 'Escape') {
        editor.setCell(at, before, true);
        done('here');
      } else return void e.stopPropagation();
      e.preventDefault();
    }
    e.stopPropagation();
  }

  // 고른 칸

  function onkeydown(e: KeyboardEvent): void {
    if (e.target !== root || e.isComposing || e.defaultPrevented) return;
    const plain = !e.ctrlKey && !e.metaKey && !e.altKey;
    if (onundo(e)) return void e.stopPropagation();
    if (plain && !e.shiftKey && (e.key === 'Enter' || e.key === 'F2')) edit();
    else if (plain && !e.shiftKey && e.key === ' ') edit();
    else if (plain && !e.shiftKey && (e.key === 'Backspace' || e.key === 'Delete')) editor.setCell(at, undefined);
    else if (plain && col.t === 'money' && /^[\d.-]$/.test(e.key)) {
      // 누른 글자는 숫자 칸에 들어간다
      edit(undefined, true);
      return void e.stopPropagation();
    } else return onkey?.(e);
    e.preventDefault();
    e.stopPropagation();
  }

  function onclick(e: MouseEvent): void {
    const t = e.target as Element;
    // 이 칸에서 연 창을 눌렀다. 칸이 놓인 카드는 아니다
    const pop = t.closest('.pop');
    if (pop && root?.contains(pop)) return;
    if (e.button !== 0 || e.shiftKey || t.closest('a, button, input, .line')) return;
    if (col.t === 'check') root?.focus({ preventScroll: true });
    // 글을 고르던 중이면 고치지 않는다
    else if (getSelection()?.isCollapsed !== false) edit({ x: e.clientX, y: e.clientY });
  }

  function shown(): string {
    if (value === undefined) return '';
    if (col.t === 'money') return money(value as number);
    if (col.t === 'datetime') return dateLabel(value as string);
    if (col.t === 'kind') return kindOf(col, value)?.name ?? '';
    return col.t === 'check' ? '' : plainCell(col, value, editor.page);
  }

  function oncopy(e: ClipboardEvent): void {
    if (e.target !== root || getSelection()?.isCollapsed === false || !e.clipboardData) return;
    e.preventDefault();
    e.stopPropagation();
    e.clipboardData.setData('text/plain', shown());
    if (e.type === 'cut') editor.setCell(at, undefined);
  }

  function onpaste(e: ClipboardEvent): void {
    if (e.defaultPrevented || busy) return;
    const got = incoming(e.clipboardData);
    const text = clean(e.clipboardData?.getData('text/plain') ?? '');
    e.preventDefault();
    if (got.files.length + got.folders.length > 0) {
      if (col.t === 'content') addFiles(got, lengthOf(pieces));
      else toast.show('파일은 내용 칸에 넣을 수 있어요.');
    } else if (col.t === 'content' && text !== '') editor.setCell(at, [text]);
    else if (col.t === 'money' && numberOf(text) !== undefined) editor.setCell(at, numberOf(text));
  }

  function takes(e: DragEvent): boolean {
    return col.t === 'content' && !clashed && editor.state !== 'gone' && e.dataTransfer?.types.includes('Files') === true && !document.querySelector('dialog[open]');
  }

  function ondragover(e: DragEvent): void {
    if (!e.dataTransfer || !takes(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    over = true;
  }

  function ondrop(e: DragEvent): void {
    over = false;
    if (!takes(e)) return;
    e.preventDefault();
    addFiles(incoming(e.dataTransfer), lengthOf(pieces));
  }

  function write(c: Piece[]): void {
    editor.setCell(at, c, true);
  }

</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_static_element_interactions -->
<svelte:element
  this={tag}
  class="cell {col.t}"
  class:r={col.t === 'money' && tag === 'td'}
  class:n={col.t === 'datetime'}
  class:editing
  class:clashed
  class:over
  bind:this={root}
  role={tag === 'td' ? 'gridcell' : 'group'}
  aria-label={tag === 'td' ? undefined : label}
  data-cell="{row} {col.id}"
  {tabindex}
  {onkeydown}
  {onclick}
  {oncopy}
  oncut={oncopy}
  {onpaste}
  {ondragover}
  ondragleave={() => (over = false)}
  {ondrop}
  onfocusin={() => {
    editor.caret = { id: block, at: 0, cell: { row, col: col.id } };
    onfocus?.();
  }}
>
  {#if col.t === 'check'}
    <CheckBox checked={value === true} label="{label} {value === true ? '함' : '안 함'}" tabindex={-1} disabled={clashed} onchange={toggle} />
  {:else if editing && col.t === 'content'}
    <Line
      bind:this={line}
      bind:el={lineEl}
      page={editor.page}
      {pieces}
      breaks
      {label}
      onchange={write}
      onkey={onlinekey}
      onenter={() => done('down')}
      {ontyped}
      {onmoved}
      onfiles={(got) => addFiles(got, caret)}
      onblur={left}
      onremind={(n, _, el) => (open = { what: 'when', at: n, text: textNow(), el })}
      oncompose={(on) => (on ? editor.hold(block, at) : editor.release(block))}
    />
  {:else if editing}
    <input class="num" size="1" inputmode="decimal" aria-label={label} bind:this={input} bind:value={draft} {oninput} onkeydown={oninputkey} onblur={left} />
  {:else}
    <CellView page={editor.page} {col} {value} />
  {/if}

  {#if slash?.mark === ':' && root}
    <Popover label="글 속 아이콘" anchor={root} point={() => (slash && lineEl ? dom.charRect(lineEl, slash.at) : null)} focus={false} width={384} onclose={() => (slash = null)}>
      <div class="pad"><IconGrid bind:this={iconGrid} {icons} label="글 속 아이콘" onpick={pickIcon} /></div>
    </Popover>
  {:else if slash && root}
    {@const label = slash.mark === '/' ? '넣을 것' : '부를 사용자'}
    <Popover {label} anchor={root} point={() => (slash && lineEl ? dom.charRect(lineEl, slash.at) : null)} focus={false} width={280} onclose={() => (slash = null)}>
      <Menu bind:this={menu} {label} {items} empty="찾는 것이 없어요." onpick={pickSlash} onclose={() => (slash = null)} />
    </Popover>
  {:else if open?.what === 'ref' && root}
    <PagePicker label="참조할 페이지" anchor={root} except={editor.id} onpick={pickRef} onclose={closePicker} />
  {:else if open?.what === 'file' && root}
    <FilePicker anchor={root} onpick={pickFile} onclose={closePicker} />
  {:else if open?.what === 'remind' && root}
    <Popover label="리마인더" anchor={root} width={360} onclose={closePicker}>
      <ReminderMenu focus onpick={pickRemind} onclose={closePicker} />
    </Popover>
  {:else if open?.what === 'when' && remindOf(open.at) !== undefined}
    <Popover label="리마인더" anchor={open.el} width={360} onclose={closePicker}>
      <ReminderMenu focus value={remindOf(open.at)} onpick={pickRemind} onremove={() => pickRemind(null)} onclose={closePicker} />
    </Popover>
  {:else if open?.what === 'kind' && root}
    <Popover label={label} anchor={root} width={300} onclose={() => (open = null)}>
      <KindPicker
        kinds={col.kinds ?? []}
        all={kindsIn(editor.tables[table])}
        value={typeof value === 'string' ? value : undefined}
        onpick={(id) => {
          editor.setCell(at, id);
          open = null;
        }}
        oncreate={(kind) => {
          editor.addKind(at, kind);
          open = null;
        }}
        onmanage={() => (open = { what: 'kinds' })}
        onclose={() => (open = null)}
      />
    </Popover>
  {:else if open?.what === 'kinds' && root}
    <Popover label="구분 목록" anchor={root} width={320} onclose={() => (open = null)}>
      <KindList {editor} {table} col={col.id} />
    </Popover>
  {:else if open?.what === 'date' && root}
    <Popover label={label} anchor={root} width={400} onclose={() => (open = null)}>
      <DateTimePicker
        value={typeof value === 'string' ? value : ''}
        clearable={value !== undefined}
        onpick={(v) => {
          editor.setCell(at, v);
          open = null;
        }}
        onclear={() => {
          editor.setCell(at, undefined);
          open = null;
        }}
      />
    </Popover>
  {/if}
</svelte:element>

<style>
  .pad { padding: 6px; }
  .cell { outline: none; }
  .cell:focus, .editing { outline: 2px solid var(--focus); outline-offset: -2px; border-radius: 4px; }
  .clashed { background: var(--sel); }
  .over { outline: 2px solid var(--acc); outline-offset: -2px; }
  td.check > :global(button) { display: block; margin: 2px 0 1px; }
  .content { cursor: text; overflow-wrap: anywhere; }
  .kind, .datetime { cursor: pointer; }
  .money { cursor: text; }
  input { display: block; width: 100%; min-width: 0; height: 1.65em; padding: 0; border: 0; background: none; outline: none; font-size: inherit; text-align: inherit; line-height: inherit; }
</style>
