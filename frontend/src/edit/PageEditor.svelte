<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { emojiOf, randomEmoji } from '../icons/emoji';
  import { ApiError } from '../lib/api';
  import { blank, isBlank, isWritten, newId, ownsDocument, type Shape } from '../lib/blocks';
  import { BLOCK_ITEMS, TURN_ITEMS } from '../lib/block-menu';
  import { isLang } from '../lib/code.svelte';
  import { fileUrl, isImage, opensInline, prepare, saveFile, type StoredFile } from '../lib/files';
  import { hold, pointIn, type Press } from '../lib/hold';
  import { incoming, sortOut, type Incoming } from '../lib/incoming';
  import { filterItems, type MenuItem } from '../lib/menu';
  import { hiddenOf, marksOf, withInside } from '../lib/outline';
  import { iconOf, own, titleOf, type Block, type PageName, type Piece } from '../lib/page';
  import { keepPlace } from '../lib/keep-place';
  import { flip, touch } from '../lib/motion';
  import { follow, lengthOf, slice, splice, textOf } from '../lib/pieces';
  import { pickFiles } from '../lib/upload';
  import { claude } from '../stores/claude.svelte';
  import { confirm } from '../stores/confirm.svelte';
  import { emoji } from '../stores/emoji.svelte';
  import type { Editor, Target } from '../stores/editor.svelte';
  import { library } from '../stores/library.svelte';
  import { lit } from '../stores/lit.svelte';
  import { locks } from '../stores/locks.svelte';
  import { network } from '../stores/network.svelte';
  import { pageActions } from '../stores/page-actions.svelte';
  import { pages } from '../stores/pages.svelte';
  import { prefs } from '../stores/prefs.svelte';
  import { requests } from '../stores/requests.svelte';
  import { router } from '../stores/route.svelte';
  import { toast } from '../stores/toast.svelte';
  import { users } from '../stores/users.svelte';
  import { viewer } from '../stores/viewer.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import BlockMenu from '../ui/BlockMenu.svelte';
  import Button from '../ui/Button.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';
  import Emoji from '../ui/Emoji.svelte';
  import IconGrid from '../ui/IconGrid.svelte';
  import IconPicker from '../ui/IconPicker.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import ReminderMenu from '../ui/ReminderMenu.svelte';
  import * as clipboard from './clipboard';
  import BlockEdit from './BlockEdit.svelte';
  import * as dom from './dom';
  import { dragBlock, placeAt, rollBy, type Drop } from './drag';
  import FilePicker from './FilePicker.svelte';
  import Line from './Line.svelte';
  import { dragPick } from './pick';
  import PagePicker from './PagePicker.svelte';
  import Referenced from './Referenced.svelte';

  let { editor }: { editor: Editor } = $props();

  // 이 화면은 편집 하나에만 쓰인다. 화면이 사라지는 중에도 부르는 자리에서 쓴다
  const self = untrack(() => editor);

  interface Slash {
    id: string;
    /** '/' 는 넣을 것, '@' 는 부를 사용자, ':' 는 글 속 아이콘 */
    mark: '/' | '@' | ':';
    /** 표시의 자리 */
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
    toggle: { t: 'toggle' },
    code: { t: 'code' },
  };

  /** 빈 텍스트 블럭에 ``` 와 언어를 쓴 것 */
  const FENCE = /^```([A-Za-z0-9+#-]{0,20})$/;

  /** ``` 로 만드는 코드의 모양 */
  function fenceShape(typed: string): Shape | null {
    const m = FENCE.exec(typed);
    if (!m) return null;
    const lang = (m[1] as string).toLowerCase();
    return isLang(lang) ? { t: 'code', lang } : { t: 'code' };
  }

  let rows: Record<string, BlockEdit | undefined> = $state({});
  let title: Line | undefined = $state();
  let body: HTMLElement | undefined = $state();
  let iconEl: HTMLElement | undefined = $state();
  let menu: Menu | undefined = $state();
  let iconGrid: IconGrid | undefined = $state();

  let current = $state<string | null>(null);
  let slash = $state.raw<Slash | null>(null);
  let open = $state.raw<{ what: 'icon' } | { what: 'block'; id: string; ids: readonly string[]; held?: Press<Held>; turn?: boolean } | { what: 'send'; id: string; ids: readonly string[] } | { what: 'ref' | 'file' | 'remind'; id: string; at: number } | { what: 'when'; id: string; at: number | null; el: HTMLElement } | null>(null);
  /** 여러 블럭을 고른 범위. head 쪽을 늘리고 줄인다 */
  let range = $state.raw<{ anchor: string; head: string } | null>(null);
  let picking = $state(false);
  let drop = $state.raw<Drop | null>(null);
  /** 아래 빈 곳을 눌러 만든 블럭. 아무것도 쓰지 않고 떠나면 지운다 */
  let fresh: string | null = null;
  /** 누르고 있는 중. 누른 것이 메뉴를 여는지는 손을 뗀 뒤에 안다 */
  let pressing = false;
  let referenced = $state.raw<PageName[] | null>(null);
  let dragged = false;
  /** 크기를 고치는 사진 블럭 */
  let sizing = $state<string | null>(null);
  let over: ReturnType<typeof setTimeout> | undefined;

  /** 파일을 끄는 동안 브라우저는 이보다 자주 알린다 */
  const OVER = 800;

  const marks = $derived(marksOf(editor.blocks));
  /** 접힌 토글 안의 블럭 */
  const hidden = $derived(hiddenOf(editor.blocks, (id) => prefs.opened.has(id)));
  /** 고른 범위. 보이는 블럭만 */
  const picked = $derived.by(() => {
    if (!range) return [];
    const ids = editor.blocks.filter((b) => !hidden.has(b.id)).map((b) => b.id);
    const [a, b] = [ids.indexOf(range.anchor), ids.indexOf(range.head)];
    return a < 0 || b < 0 ? [] : ids.slice(Math.min(a, b), Math.max(a, b) + 1);
  });
  /** 고른 블럭과 그 안쪽. 옮기고 지우고 복사하는 것은 이것이다 */
  const chosen = $derived(withInside(editor.blocks, picked));
  const names = $derived(users.list.map((u): MenuItem => ({ id: String(u.id), label: u.name, ...(emojiOf(u.emoji) ? { emoji: u.emoji } : { icon: 'user' }) })));
  const items = $derived(slash && slash.mark !== ':' ? filterItems(slash.mark === '/' ? BLOCK_ITEMS : names, slash.query) : []);
  const icons = $derived(slash?.mark === ':' ? emoji.find(slash.query) : []);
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
    if (to !== 'title') reveal(to.id);
    await tick();
    if (to === 'title') title?.focus(-1);
    else rows[to.id]?.focus(to.at, to.cell);
  }

  onMount(() => {
    self.around = around;
    self.goto = (to) => void go(to);
    const down = (): void => void (pressing = true);
    const up = (): void => void (pressing = false);
    window.addEventListener('pointerdown', down, true);
    window.addEventListener('pointerup', up, true);
    window.addEventListener('pointercancel', up, true);
    return () => {
      window.removeEventListener('pointerdown', down, true);
      window.removeEventListener('pointerup', up, true);
      window.removeEventListener('pointercancel', up, true);
      self.goto = null;
      // 사라진 칸은 초점이 빠졌다고 알리지 않기도 한다
      self.writing = null;
      if (self.around === around) self.around = null;
      clearTimeout(over);
    };
  });

  function writeBelow(): void {
    const to = editor.blankAfter(editor.blocks.at(-1)?.id ?? null);
    fresh = to !== null && to !== 'title' ? to.id : null;
    void go(to);
  }

  /** 아래 빈 곳을 눌러 만든 블럭에서 아무것도 쓰지 않고 떠났으면 지운다. 블럭 사이를 띄우려고 둔 빈 블럭은 두므로 맨 끝일 때만 지운다 */
  function leftFresh(id: string): void {
    const check = (): void => {
      // 다른 앱에 갔다 오거나, 그 블럭에 다시 들어갔거나, 그 블럭의 메뉴를 열었으면 둔다
      if (fresh !== id || !document.hasFocus() || document.activeElement?.closest(`[data-block="${id}"]`)) return;
      if (drop || (open !== null && 'id' in open && open.id === id)) return;
      fresh = null;
      if (editor.blocks.at(-1)?.id === id) editor.dropBlank(id);
    };
    if (!pressing) {
      setTimeout(check);
      return;
    }
    const stop = new AbortController();
    const later = (): void => {
      stop.abort();
      setTimeout(check);
    };
    window.addEventListener('pointerup', later, { signal: stop.signal });
    window.addEventListener('pointercancel', later, { signal: stop.signal });
  }

  /** 표마다 행마다 칸의 값 */
  function cellShapes(): Map<string, Map<string, string>> {
    const out = new Map<string, Map<string, string>>();
    for (const [id, t] of Object.entries(editor.tables)) {
      if (!t) continue;
      for (const r of t.rows) out.set(`${id} ${r.id}`, new Map(t.cols.map((c) => [c.id, JSON.stringify(own(r, c.id) ?? null)])));
    }
    return out;
  }

  /** 다른 곳에서 바뀐 칸을 비춘다. 칸이 보이지 않는 캘린더와 목록에서는 그 행을 비춘다 */
  function touchCells(before: Map<string, Map<string, string>>): void {
    for (const [key, now] of cellShapes()) {
      const was = before.get(key);
      if (!was) continue;
      const row = key.slice(key.indexOf(' ') + 1);
      const changed = [...now].filter(([col, v]) => was.has(col) && was.get(col) !== v).map(([col]) => col);
      if (changed.length === 0) continue;
      const cells = changed.flatMap((col) => [...document.querySelectorAll(`[data-cell="${CSS.escape(row)} ${CSS.escape(col)}"]`)]);
      for (const el of cells) touch(el);
      if (cells.length === 0) for (const el of document.querySelectorAll(`[data-entry="${CSS.escape(row)}"], li[data-row="${CSS.escape(row)}"]`)) touch(el);
    }
  }

  /** 다른 곳의 변경이 들어와도 쓰던 자리, 고른 것, 열린 메뉴, 굴린 자리를 지킨다 */
  function around(): () => void {
    const place = body ? keepPlace(body) : undefined;
    const play = body ? flip(body, 'data-block', { enter: true, exit: true }) : undefined;
    const shapes = new Map(editor.blocks.map((b) => [b.id, JSON.stringify(b)]));
    const cellsBefore = cellShapes();
    const order = editor.blocks.map((b) => b.id);
    const chosen = picked;
    const textIn = (id: string): string | null => {
      const b = editor.get(id);
      return isWritten(b) && !editor.conflicts.has(id) ? textOf(b.c) : null;
    };
    const typing = slash?.id ?? (open !== null && 'at' in open ? open.id : null);
    const typed = typing === null ? null : textIn(typing);
    const at = document.activeElement;
    const row = at instanceof HTMLElement && body?.contains(at) ? at.closest<HTMLElement>('[data-block]') : null;
    const line = row && at instanceof HTMLElement && at.classList.contains('line') ? at : null;
    const span = line && dom.selection(line);
    const written = line ? textOf(dom.read(line)) : '';

    return () => {
      keepRange(order, chosen);
      const now = typing === null ? null : textIn(typing);
      const shift = (n: number): number | null => (typed === null || now === null ? null : follow(typed, now, n));
      if (slash) {
        const to = shift(slash.at);
        slash = to !== null && now?.[to] === slash.mark ? { ...slash, at: to } : null;
      }
      if (open?.what === 'when' && open.at === null) {
        if (editor.get(open.id)?.t !== 'remind') open = null;
      } else if (open !== null && 'at' in open && open.at !== null) {
        const to = shift(open.at);
        open = to === null ? null : { ...open, at: to };
      } else if (open?.what === 'block' || open?.what === 'send') {
        const o = open;
        open = editor.get(o.id) ? { ...o, ids: o.ids.filter((id) => editor.get(id)) } : null;
      }
      void tick().then(() => {
        place?.();
        play?.();
        for (const b of editor.blocks) if (shapes.has(b.id) && shapes.get(b.id) !== JSON.stringify(b)) touch(rows[b.id]?.element());
        touchCells(cellsBefore);
        if (!row || !(at instanceof HTMLElement) || document.activeElement === at) return;
        if (at.isConnected) {
          // 자리를 옮기면 초점이 빠진다
          at.focus({ preventScroll: true });
          if (line && span) {
            const text = textOf(dom.read(line));
            dom.select(line, follow(written, text, span.from), follow(written, text, span.to));
          }
        } else if (document.activeElement === document.body && editor.get(row.dataset.block ?? '')) {
          // 누르던 것이 다른 것으로 바뀌었다
          const id = row.dataset.block ?? '';
          rows[id]?.focus(0, self.caret?.id === id ? self.caret.cell : undefined);
        } else if (document.activeElement === document.body) {
          const i = order.indexOf(row.dataset.block ?? '');
          const near = order.slice(0, Math.max(0, i)).findLast((id) => editor.get(id)) ?? editor.blocks[0]?.id;
          if (near !== undefined) rows[near]?.focus(-1);
        }
      });
    };
  }

  /** 고른 블럭 가운데 남은 것을 이어진 만큼 고른다. 고르지 않았던 블럭은 들어가지 않는다 */
  function keepRange(order: readonly string[], chosen: readonly string[]): void {
    if (!range || chosen.length === 0) return;
    const down = order.indexOf(range.anchor) <= order.indexOf(range.head);
    const head = range.head;
    let best: string[] = [];
    let run: string[] = [];
    const close = (): void => {
      const from = run.findIndex((id) => chosen.includes(id));
      const trimmed = from < 0 ? [] : run.slice(from, run.findLastIndex((id) => chosen.includes(id)) + 1);
      if (trimmed.includes(head) || (trimmed.length > best.length && !best.includes(head))) best = trimmed;
      run = [];
    };
    for (const { id } of editor.blocks) {
      if (chosen.includes(id) || !order.includes(id)) run.push(id);
      else close();
    }
    close();
    const [first, last] = [best[0], best.at(-1)];
    if (first === undefined || last === undefined) range = null;
    else range = down ? { anchor: first, head: last } : { anchor: last, head: first };
  }

  function failed(e: unknown): void {
    if (!(e instanceof ApiError)) throw e;
    if (e.code === 'referenced') referenced = (e.body.pages as PageName[] | undefined) ?? [];
    else toast.show(e.status === 409 ? '그사이 바뀌었어요. 다시 해 주세요.' : e.message);
  }

  // 여러 블럭 고르기

  function pick(anchor: string, head: string): void {
    range = { anchor, head };
    slash = null;
    current = null;
    getSelection()?.removeAllRanges();
    body?.focus({ preventScroll: true });
  }

  function extend(by: -1 | 1): void {
    const next = range && neighbor(range.head, by);
    if (!range || !next) return;
    range = { ...range, head: next.id };
    rows[next.id]?.element()?.scrollIntoView({ block: 'nearest' });
  }

  function pickAll(): void {
    const first = editor.blocks[0];
    const last = editor.blocks.at(-1);
    if (first && last) pick(first.id, last.id);
  }

  function pickKey(e: KeyboardEvent): void {
    if (e.target !== body || !range || picked.length === 0 || e.isComposing) return;
    if (isUndo(e)) {
      range = null;
      return;
    }
    const by = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    const ctrl = e.ctrlKey || e.metaKey;
    if (e.key === 'Tab' && !e.altKey && !ctrl) tab(chosen, e.shiftKey ? -1 : 1);
    else if (by !== 0 && e.altKey && !ctrl) {
      moving(() => editor.step(chosen, by));
      void tick().then(() => range && rows[range.head]?.element()?.scrollIntoView({ block: 'nearest' }));
    } else if (by !== 0 && e.shiftKey && !ctrl) extend(by);
    else if (by !== 0 && !ctrl) {
      const edge = (by < 0 ? picked[0] : picked.at(-1)) as string;
      range = null;
      enterBlock(neighbor(edge, by) ?? editor.get(edge), by);
    } else if (ctrl && e.key.toLowerCase() === 'a') pickAll();
    else if (ctrl) return;
    else if (e.key === 'Backspace' || e.key === 'Delete') void remove(chosen);
    else if (e.key === 'Escape') range = null;
    else if (e.key === 'Enter') {
      const to = { id: range.head, at: -1 };
      range = null;
      void go(to);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }

  function oncopy(e: ClipboardEvent): void {
    const at = document.activeElement;
    if (picked.length === 0 || !e.clipboardData || (at !== body && !at?.classList.contains('grip'))) return;
    const blocks = editor.blocks.filter((b) => chosen.includes(b.id));
    e.preventDefault();
    if (e.type === 'cut' && blocks.some(ownsDocument)) {
      toast.show('페이지와 표는 잘라낼 수 없어요. 다른 페이지로 옮기기를 써 주세요.');
      return;
    }
    e.clipboardData.setData('text/plain', clipboard.copy(blocks, editor.page));
    if (e.type === 'cut') void remove(chosen);
  }

  function onpointerdown(e: PointerEvent): void {
    const t = e.target as Element;
    if (e.button !== 0 || e.pointerType === 'touch' || !body) return;
    // 메뉴와 모달은 고른 것을 두고 쓴다
    if (t.closest('.grip, .pop, dialog')) return;
    const row = t.closest<HTMLElement>('[data-block]')?.dataset.block;
    if (e.shiftKey && row) {
      const from = range?.anchor ?? (current !== null && editor.get(current) ? current : null);
      if (from !== null && from !== row) {
        e.preventDefault();
        pick(from, row);
        return;
      }
    }
    range = null;
    if (!t.closest('main') || t.closest('button:not(.rest), a, input, section, th, h1, .top')) return;
    dragPick(e, body, {
      onpick: (anchor, head) => {
        picking = true;
        pick(anchor, head);
      },
      onend: () => (picking = false),
    });
  }

  // 손잡이가 고른 블럭의 것이면 고른 것 모두에 쓴다. 안쪽 블럭도 함께 간다
  function group(id: string): readonly string[] {
    return chosen.includes(id) ? chosen : withInside(editor.blocks, [id]);
  }

  // 들여쓰기와 토글

  /** 접힌 토글 안에 있으면 펼친다 */
  function reveal(id: string): void {
    prefs.reveal(editor.blocks, id);
  }

  // 고를 것이 있거나 처리 중이거나 비추는 블럭은 접힌 채 두지 않는다
  $effect(() => {
    const ids = [...editor.conflicts.keys(), ...lit.blocks, ...locks.ids];
    untrack(() => ids.forEach(reveal));
  });

  function tab(ids: readonly string[], by: -1 | 1): void {
    if (ids.length === 0) return;
    slash = null;
    // 접힌 토글 안으로 들여 쓰면 토글을 편다. 글을 쓰는 중의 일이라 움직이지 않는다
    if (editor.indent(ids, by) && by > 0) for (const id of ids) reveal(id);
  }

  /** 접고 펼 때 안쪽은 나타나거나 사라지고 아래는 자리를 옮긴다 */
  function fold(id: string): void {
    const open = !prefs.opened.has(id);
    moving(() => prefs.setOpened(id, open), { enter: true, exit: true });
    // 접힌 안쪽에 있던 커서는 토글로 온다
    if (!open && current !== null && current !== id && withInside(editor.blocks, [id]).includes(current)) void go({ id, at: -1 });
  }

  function inside(id: string): void {
    const i = editor.blocks.findIndex((b) => b.id === id);
    void go(moving(() => editor.insert(id, blank({ t: 'text' }, [], (marks[i]?.depth ?? 0) + 1))));
  }

  // 옮겨 다니기

  /** 이 블럭 다음에 놓을 때의 자리. 접힌 안쪽이 있으면 그 뒤다 */
  function landing(after: string | null): string | null {
    if (after === null) return null;
    let i = editor.blocks.findIndex((b) => b.id === after);
    while (i >= 0 && hidden.has(editor.blocks[i + 1]?.id ?? '')) i += 1;
    return editor.blocks[i]?.id ?? after;
  }

  /** 보이는 이웃 블럭 */
  function neighbor(id: string, by: -1 | 1): Block | undefined {
    const list = editor.blocks.filter((b) => !hidden.has(b.id) || b.id === id);
    const i = list.findIndex((b) => b.id === id);
    return i < 0 ? undefined : list[i + by];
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

  function leaveTable(b: Block, by: -1 | 0 | 1): void {
    const next = by === 0 ? b : neighbor(b.id, by);
    if (next) by === 0 ? rows[b.id]?.focus(0) : enterBlock(next, by);
    else if (by < 0) title?.focus(-1);
    else void go(editor.blankAfter(b.id));
  }

  function step(id: string, by: -1 | 1, at: number): void {
    moving(() => editor.step(withInside(editor.blocks, [id]), by));
    void go({ id, at });
  }

  function isUndo(e: KeyboardEvent): boolean {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return false;
    const key = e.key.toLowerCase();
    const redo = key === 'y' || (key === 'z' && e.shiftKey);
    if (!redo && key !== 'z') return false;
    e.preventDefault();
    slash = null;
    void go(moving(() => (redo ? editor.redo() : editor.undo()), { enter: true }));
    return true;
  }

  function onkey(b: Block, e: KeyboardEvent, at: dom.Span): void {
    if (slash?.mark === ':') {
      if (iconGrid?.handleKey(e)) return;
      if (e.key === 'Escape') {
        e.preventDefault();
        slash = null;
        return;
      }
    } else if (slash && menu?.handleKey(e)) return;
    if (isUndo(e) || !isWritten(b)) return;
    const plain = !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey;
    const caret = at.from === at.to;
    const end = lengthOf(b.c);
    const el = rows[b.id]?.element()?.querySelector<HTMLElement>('.line');
    const up = e.key === 'ArrowUp';
    if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'a' && at.from === 0 && at.to === end) {
      e.preventDefault();
      pickAll();
      return;
    }
    const done = (run: () => void): void => {
      e.preventDefault();
      run();
    };
    if (up || e.key === 'ArrowDown') {
      const by = up ? -1 : 1;
      if (e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey && el) {
        const s = getSelection();
        const head = s?.focusNode && el.contains(s.focusNode) ? dom.offsetOf(el, s.focusNode, s.focusOffset) : at.to;
        if (dom.atEdge(el, head, up ? 'top' : 'bottom')) done(() => pick(b.id, (neighbor(b.id, by) ?? b).id));
        return;
      }
      if (e.altKey && !e.shiftKey && !e.ctrlKey) done(() => step(b.id, by, at.to));
      else if (plain && caret && el && dom.atEdge(el, at.to, up ? 'top' : 'bottom')) {
        const next = neighbor(b.id, by);
        if (up || next) done(() => enterBlock(next, by, dom.rectAt(el, at.to).left));
      }
    } else if (e.key === 'Escape') {
      done(() => rows[b.id]?.focusGrip());
    } else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      done(() => void askAi(b.id));
    } else if (!plain || !caret) {
      return;
    } else if (e.key === 'ArrowLeft' && at.to === 0) {
      done(() => enterBlock(neighbor(b.id, -1), -1));
    } else if (e.key === 'ArrowRight' && at.to === end) {
      done(() => enterBlock(neighbor(b.id, 1), 1));
    } else if (e.key === 'Backspace' && at.to === 0) {
      done(() => void go(editor.back(b.id, hidden)));
    } else if (e.key === 'Delete' && at.to === end) {
      done(() => void go(editor.forward(b.id, hidden)));
    }
  }

  function onblockkey(b: Block, e: KeyboardEvent, where: 'block' | 'grip'): void {
    if (e.isComposing || isUndo(e) || e.ctrlKey || e.metaKey) return;
    const by = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    if (by !== 0 && e.shiftKey && !e.altKey) {
      pick(b.id, (neighbor(b.id, by) ?? b).id);
    } else if (e.shiftKey && e.key === 'Enter' && where === 'block' && b.t === 'table') {
      void go(editor.blankAfter(b.id));
    } else if (e.shiftKey) {
      return;
    } else if (by !== 0 && e.altKey) {
      moving(() => editor.step(group(b.id), by));
      void tick().then(() => (where === 'grip' ? rows[b.id]?.focusGrip() : rows[b.id]?.focus(0)));
    } else if (by !== 0) {
      const next = neighbor(b.id, by);
      if (where === 'block') enterBlock(next, by);
      else if (next) rows[next.id]?.focusGrip();
    } else if (e.key === 'Escape') {
      // 블럭이나 손잡이에 선 것은 바깥이 없어 초점을 푼다
      (document.activeElement as HTMLElement | null)?.blur();
    } else if (e.key === 'Backspace' || e.key === 'Delete') {
      void remove(group(b.id));
    } else if (where === 'block' && e.key === ' ' && b.t === 'file') {
      openFile(b.id);
    } else if (where === 'block' && e.key === 'Enter' && rows[b.id]?.enter()) {
      // 표 안의 칸에 섰다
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
    // 코드 안에서는 메뉴와 자동 변환을 하지 않는다
    if (!isWritten(now) || now.t === 'code') return;
    const text = textOf(now.c);
    const mark = text[at - 1];
    if ((mark === '/' || mark === '@' || mark === ':') && (at === 1 || /\s/.test(text[at - 2] ?? ''))) {
      slash = { id: b.id, mark, at: at - 1, query: '' };
      if (mark === '@') void users.load();
      if (mark === ':') void emoji.load();
      return;
    }
    if (now.t !== 'text') return;
    const head = text.slice(0, at);
    const fence = at === text.length && /\s$/.test(head) ? fenceShape(head.slice(0, -1)) : null;
    if (fence) void go(editor.convertFrom(b.id, at, fence));
    else if (/^-\s$/.test(head)) void go(editor.convertFrom(b.id, at, { t: 'bullet' }));
    else if (/^1\.\s$/.test(head)) void go(editor.convertFrom(b.id, at, { t: 'number' }));
    else if (/^ㅁ\s$/.test(head)) void go(editor.convertFrom(b.id, at, { t: 'check', on: false }));
    else if (/^>\s$/.test(head)) void go(editor.convertFrom(b.id, at, { t: 'toggle' }));
  }

  /** '/', '@', ':' 를 친 글자의 자리. 그 메뉴는 블럭 대신 여기에 붙는다 */
  function markRect(): DOMRect | null {
    const s = slash;
    const line = s ? rows[s.id]?.element()?.querySelector<HTMLElement>('[contenteditable]') : null;
    return s && line ? dom.charRect(line, s.at) : null;
  }

  function onmoved(b: Block, at: number): void {
    editor.caret = { id: b.id, at };
    if (!slash || slash.id !== b.id) return;
    const now = editor.get(b.id);
    const typed = isWritten(now) ? textOf(now.c).slice(slash.at, at) : '';
    const query = typed.slice(1);
    const lost = !typed.startsWith(slash.mark) || query.includes('\n') || query.startsWith(' ') || (slash.mark === ':' && query.includes(' '));
    // 찾는 것이 없는데 계속 쓰면 그냥 글이다
    if (lost || (query.endsWith(' ') && filterItems(slash.mark === '/' ? BLOCK_ITEMS : names, query).length === 0)) slash = null;
    else if (query !== slash.query) slash = { ...slash, query };
  }

  function pickSlash(what: string): void {
    const s = slash;
    const b = s && editor.get(s.id);
    slash = null;
    if (!s || !isWritten(b)) return;
    if (s.mark === '@') return mention(s, b.c, what);
    editor.write(b.id, splice(b.c, s.at, s.at + 1 + s.query.length));
    const shape = SHAPES[what];
    if (shape) {
      editor.convert(b.id, shape);
      void go({ id: b.id, at: s.at });
    } else if (what === 'pageref') open = { what: 'ref', id: b.id, at: s.at };
    else if (what === 'remind') open = { what: 'remind', id: b.id, at: s.at };
    else if (what === 'page') void addPage(b.id);
    else if (what === 'fileref') open = { what: 'file', id: b.id, at: s.at };
    else if (what === 'upload') void chooseFiles(b.id, s.at);
  }

  // 요청

  async function askAi(id: string): Promise<void> {
    const b = editor.get(id);
    if (b?.t !== 'text' || isBlank(b) || editor.state === 'gone' || claude.blocked) return;
    slash = null;
    const sent = requests.sendBlock(editor, id);
    void go({ id, at: 0 });
    const why = await sent;
    if (why !== '') {
      toast.show(why, 6000);
      if (document.activeElement === document.body) void go({ id, at: -1 });
    }
  }

  /** 초점을 둔 곳이 없을 때의 Esc 는 하나뿐인 요청을 멈춘다 */
  function onwindowkey(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing || e.defaultPrevented || e.target !== document.body || document.querySelector('dialog[open], .pop[role=dialog]')) return;
    const here = requests.active.filter((j) => j.block !== null && requests.isMine(j.id) && editor.get(j.block));
    const [only] = here;
    if (here.length === 1 && only) void requests.cancel(only.id);
  }

  function pickIcon(name: string): void {
    const s = slash;
    const b = s && editor.get(s.id);
    slash = null;
    if (!s || !isWritten(b)) return;
    editor.write(b.id, splice(b.c, s.at, s.at + 1 + s.query.length, [{ icon: name }]));
    void go({ id: b.id, at: s.at + 1 });
  }

  // 멘션과 리마인더

  function mention(s: Slash, c: readonly Piece[], what: string): void {
    const u = users.list.find((x) => String(x.id) === what);
    if (!u) return;
    editor.knowUser(u.id, u.name);
    editor.write(s.id, splice(c, s.at, s.at + 1 + s.query.length, [{ user: u.id }, ' ']));
    void go({ id: s.id, at: s.at + 2 });
  }

  function remindOf(id: string, at: number | null): string | undefined {
    const b = editor.get(id);
    if (!isWritten(b)) return undefined;
    if (at === null) return b.t === 'remind' ? b.at : undefined;
    const [p] = slice(b.c, at, at + 1);
    return p !== undefined && typeof p !== 'string' && 'remind' in p ? p.remind : undefined;
  }

  function pickRemind(when: string | null): void {
    const o = open;
    open = null;
    if (o?.what === 'remind' && when !== null) void go(editor.addRemind(o.id, o.at, when));
    else if (o?.what === 'when') void go(o.at === null ? editor.setRemind(o.id, when) : editor.setRemindAt(o.id, o.at, when));
  }

  // 파일

  async function chooseFiles(id: string, at: number): Promise<void> {
    const text = (): string | null => {
      const b = editor.get(id);
      return isWritten(b) ? textOf(b.c) : null;
    };
    const before = text() ?? '';
    const files = accept({ files: await pickFiles(), folders: [] });
    // 고르는 동안 다른 곳에서 글이 바뀔 수 있다
    const now = text();
    const to = now === null ? at : follow(before, now, at);
    if (files.length === 0) void go({ id, at: to });
    else if (now === null || isBlank(editor.get(id))) void go(editor.attach(now === null ? (editor.blocks.at(-1)?.id ?? null) : id, files));
    else void go(editor.attachText(id, to, files));
  }

  /** 올릴 수 있는 것. 나머지는 까닭을 알린다 */
  function accept(got: Incoming): File[] {
    const { files, why } = sortOut(got);
    if (why !== '') toast.show(why, 6000);
    return editor.state === 'gone' ? [] : files;
  }

  function addFiles(after: string | null, got: Incoming): void {
    const files = accept(got);
    if (files.length === 0) return;
    slash = null;
    range = null;
    void go(editor.attach(after, files));
  }

  /** 글 칸이 아닌 곳에 서서 붙여 넣은 파일 */
  function onpaste(e: ClipboardEvent): void {
    const at = document.activeElement;
    if (e.defaultPrevented || !(at instanceof HTMLElement) || !body?.contains(at)) return;
    const id = at === body ? picked.at(-1) : at.closest<HTMLElement>('[data-block]')?.dataset.block;
    const got = incoming(e.clipboardData);
    if (id === undefined || got.files.length + got.folders.length === 0) return;
    e.preventDefault();
    addFiles(id, got);
  }

  function takes(e: DragEvent): boolean {
    return e.dataTransfer?.types.includes('Files') === true && editor.state !== 'gone' && !document.querySelector('dialog[open]');
  }

  function ondragover(e: DragEvent): void {
    // 표의 칸이 받는다
    if (e.defaultPrevented) return endDrag();
    if (!body || !e.dataTransfer || !takes(e)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
    const scroller = body.closest<HTMLElement>('[data-scroll]');
    const by = rollBy(e.clientY, scroller);
    if (by !== 0) scroller?.scrollBy(0, by);
    drop = { ids: [], y: placeAt(body, e.clientY).line };
    // 끌기를 그만두면 아무 알림도 없을 수 있다
    clearTimeout(over);
    over = setTimeout(() => (drop = null), OVER);
  }

  function endDrag(): void {
    clearTimeout(over);
    drop = null;
  }

  function ondragleave(e: DragEvent): void {
    // 창 밖으로 나갔다
    if (e.relatedTarget === null) endDrag();
  }

  function ondrop(e: DragEvent): void {
    endDrag();
    if (e.defaultPrevented || !body || !takes(e)) return;
    e.preventDefault();
    const only = editor.blocks[0];
    const alone = editor.blocks.length === 1 && only !== undefined && isBlank(only);
    const { after } = placeAt(body, e.clientY);
    const files = accept(incoming(e.dataTransfer));
    if (files.length > 0) void go(alone ? editor.attach(only.id, files) : editor.attach(landing(after), files, false));
  }

  function openFile(id: string): void {
    const b = editor.get(id);
    const meta = b?.t === 'file' ? own(editor.page.files, b.file) : undefined;
    if (b?.t !== 'file' || !meta) return;
    if (isImage(meta)) viewer.open(`${b.id}:${b.file}:0`);
    else if (opensInline(meta)) window.open(fileUrl(b.file), '_blank', 'noopener,noreferrer');
    else saveFile(b.file, meta.name);
  }

  /** 그 종류의 블럭에만 있는 메뉴. 모바일은 글이 있는 텍스트 블럭의 요청도 여기서 한다 */
  function fileItems(id: string, ids: readonly string[]): MenuItem[] {
    const top = editor.get(id);
    const ask = !viewport.desktop && !claude.blocked && ids.length === 1 && top?.t === 'text' && !isBlank(top) && !requests.busy(id) && !editor.conflicts.has(id);
    const turn = turning(id).length > 0;
    return [...(ask ? [{ id: 'ask', label: 'AI 에게 요청', icon: 'sparkle' } as const] : []), ...(turn ? [{ id: 'turn', label: '바꾸기', icon: 'arrows-clockwise' } as const] : []), ...kindItems(id, ids)];
  }

  /** '바꾸기' 로 종류를 바꿀 블럭. 고른 블럭이면 고른 것 모두, 아니면 그 블럭 하나다. 안쪽 블럭은 들지 않는다 */
  function turning(id: string): string[] {
    const ids = picked.includes(id) ? picked : [id];
    return ids.filter((i) => {
      const b = editor.get(i);
      return isWritten(b) && b.t !== 'remind' && !editor.conflicts.has(i) && !locks.ids.has(i) && !requests.busy(i);
    });
  }

  /** '바꾸기' 의 목록. 고른 블럭이 모두 같은 종류면 그 종류에 표시한다 */
  function turnItems(id: string): MenuItem[] {
    const kinds = new Set(turning(id).map((i) => {
      const b = editor.get(i);
      return b?.t === 'heading' ? `heading${b.level}` : (b?.t ?? '');
    }));
    const [only] = kinds;
    return TURN_ITEMS.map((i) => ({ ...i, end: undefined, checked: kinds.size === 1 && only === i.id }));
  }

  function turn(id: string, what: string): void {
    const shape = SHAPES[what];
    const ids = turning(id);
    open = null;
    if (!shape || ids.length === 0) return;
    if (shape.t === 'code' && ids.some((i) => editor.uploading([i]))) toast.show('올리는 중인 파일이 있어요. 다 올린 뒤 바꿔 주세요.');
    moving(() => editor.convertAll(ids, shape));
    void tick().then(() => rows[id]?.focusGrip());
  }

  function kindItems(id: string, ids: readonly string[]): MenuItem[] {
    const top = editor.get(id);
    if (top?.t === 'toggle') return [prefs.opened.has(id) ? { id: 'fold', label: '접기', icon: 'caret-down' } : { id: 'fold', label: '펼치기', icon: 'caret-right' }];
    const b = ids.length === 1 ? editor.get(ids[0] as string) : undefined;
    if (b?.t === 'remind') return [{ id: 'when', label: '때 바꾸기', icon: 'bell-ringing' }];
    const meta = b?.t === 'file' ? own(editor.page.files, b.file) : undefined;
    if (b?.t !== 'file' || !meta) return [];
    const out: MenuItem[] = [];
    if (isImage(meta)) {
      out.push({ id: 'open', label: '보기', icon: 'eye', key: 'Space' });
      out.push(b.as === 'thumb' ? { id: 'file', label: '파일로 바꾸기', icon: 'file' } : { id: 'thumb', label: '썸네일로 바꾸기', icon: 'image' });
    } else if (opensInline(meta)) out.push({ id: 'open', label: '새 창에서 열기', icon: 'eye', key: 'Space' });
    out.push({ id: 'save', label: '받기', icon: 'download-simple', ...(!opensInline(meta) && { key: 'Space' }) });
    return out;
  }

  function pickFile(file: StoredFile): void {
    const o = open;
    open = null;
    if (o?.what === 'file') void go(editor.addFile(o.id, o.at, file));
  }

  async function addPage(after: string): Promise<void> {
    const name: PageName = { id: newId('p'), title: '', icon: randomEmoji() };
    editor.addChild(after, name);
    await editor.flush();
    if (!editor.born(name.id)) {
      toast.show('페이지를 아직 만들지 못했어요.');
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
    if (o !== null && 'at' in o && o.what !== 'when') void go({ id: o.id, at: o.at });
  }

  function paste(id: string, text: string, at: dom.Span, html: string): void {
    const got = clipboard.pasted(text);
    const parts = got ? null : clipboard.codeParts(text, html);
    void go(got ? editor.pasteBlocks(id, got.blocks, got.names) : parts ? editor.pasteParts(id, parts, at) : editor.paste(id, text, at));
  }

  /** 엔터. 텍스트 블럭에 ``` 만 썼으면 코드가 된다 */
  function enter(b: Block, at: dom.Span): void {
    const now = editor.get(b.id);
    const text = isWritten(now) && now.t === 'text' ? textOf(now.c) : '';
    const fence = at.from === at.to && at.to === text.length ? fenceShape(text) : null;
    if (fence) void go(editor.convertFrom(b.id, at.to, fence));
    else void go(editor.enter(b.id, at, prefs.opened.has(b.id)));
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
    const first = editor.blocks[0];
    if (e.key === 'Tab' && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      if (first) enterBlock(first, 1);
      else void go(editor.blankAfter(null));
      return;
    }
    if (isUndo(e) || e.shiftKey || e.altKey || e.ctrlKey || e.metaKey || at.from !== at.to) return;
    const el = iconEl?.closest('article')?.querySelector<HTMLElement>('h1 .line');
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

  function pickBlock(id: string, ids: readonly string[], what: string): void {
    if (what === 'up' || what === 'down') {
      moving(() => editor.step(ids, what === 'up' ? -1 : 1));
      return;
    }
    if (what === 'turn') {
      if (open?.what === 'block') open = { ...open, turn: true };
      return;
    }
    open = null;
    if (what === 'fold') {
      fold(id);
      void tick().then(() => rows[id]?.focusGrip());
    } else if (what === 'remove') void remove(ids);
    else if (what === 'when') {
      const el = rows[id]?.element()?.querySelector<HTMLElement>('button.when');
      if (el) open = { what: 'when', id, at: null, el };
    } else if (what === 'ask') void askAi(id);
    else if (what === 'open') openFile(id);
    else if (what === 'file' || what === 'thumb') editor.showAs(id, what);
    else if (what === 'save') {
      const b = editor.get(id);
      const meta = b?.t === 'file' ? own(editor.page.files, b.file) : undefined;
      if (b?.t === 'file' && meta) saveFile(b.file, meta.name);
    } else if (editor.uploading(ids)) toast.show('올리는 중인 파일이 있어요. 다 올린 뒤 옮겨 주세요.');
    else if (ids.some((i) => editor.conflicts.has(i))) toast.show('어느 글을 쓸지 먼저 골라 주세요.');
    else if (what === 'move') open = { what: 'send', id, ids };
  }

  function askBlocks(list: readonly Block[]): Promise<boolean> {
    const only = list.length === 1 ? list[0] : undefined;
    if (only?.t === 'page') return pageActions.ask(only.page, titleOf(editor.page.pages[only.page] ?? { title: '' }));
    if (only) return confirm.ask({ title: '이 표를 지울까요?', detail: '표의 모든 행이 함께 지워져요.', action: '지우기', danger: true });
    const inner = list.reduce((n, b) => (b.t === 'page' ? n + 1 + pageActions.inside(b.page) : n), 0);
    const tables = list.filter((b) => b.t === 'table').length;
    const what = [inner > 0 ? `페이지 ${inner}개` : '', tables > 0 ? `표 ${tables}개` : ''].filter((x) => x !== '').join(', ');
    return confirm.ask({ title: `블럭 ${list.length}개를 지울까요?`, detail: `${what}의 내용도 함께 지워져요.`, action: '지우기', danger: true });
  }

  async function remove(ids: readonly string[]): Promise<void> {
    const list = editor.blocks.filter((b) => ids.includes(b.id));
    const last = list.at(-1);
    if (!last) return;
    // 요청을 지우면 처리도 멈춘다
    const stop = (): void => {
      for (const b of list) {
        const job = requests.of(b.id);
        if (job) void requests.cancel(job.id);
      }
    };
    if (!list.some(ownsDocument)) {
      range = null;
      stop();
      void go(moving(() => editor.remove(ids), { exit: true }));
      return;
    }
    if (!(await askBlocks(list))) {
      if (range) body?.focus({ preventScroll: true });
      else void go({ id: last.id, at: 0 });
      return;
    }
    stop();
    try {
      if (!(await moving(() => editor.destroy(ids), { exit: true }))) toast.show('아직 저장하지 못한 글이 있어요. 저장한 뒤 다시 해 주세요.');
      else {
        range = null;
        for (const b of list) if (b.t === 'page') pages.drop(b.page);
      }
    } catch (e) {
      failed(e);
      void editor.refresh().catch(() => undefined);
    }
  }

  async function send(ids: readonly string[], to: PageName): Promise<void> {
    open = null;
    if (editor.uploading(ids)) {
      toast.show('올리는 중인 파일이 있어요. 다 올린 뒤 옮겨 주세요.');
      return;
    }
    range = null;
    try {
      if (!(await moving(() => editor.send(ids, to.id), { exit: true }))) toast.show('아직 저장하지 못한 글이 있어요. 저장한 뒤 다시 해 주세요.');
      else toast.show(`${titleOf(to)} 로 옮겼어요.`, 5000, { label: '열기', run: () => router.go({ name: 'page', id: to.id }) });
    } catch (e) {
      failed(e);
      void editor.refresh().catch(() => undefined);
    }
  }

  /**
   * 블럭의 자리가 바뀌는 일을 움직여 보인다. 끝난 뒤의 자리로 바로 옮겨 두고 보이는 모습만 따라가므로 키와 초점은 기다리지 않는다.
   * 엔터와 지우기로 나누고 합치는 것은 글쓰기라 부르지 않는다
   */
  function moving<T>(run: () => T, how: { enter?: boolean; exit?: boolean } = {}): T {
    // 블럭이 빠져 본문이 짧아지면 맨 아래에서는 스크롤이 당겨진다. 화면의 자리로 재야 당겨진 만큼도 옮겨 가 위의 블럭이 튀지 않는다
    const play = body ? flip(body, 'data-block', { ...how, screen: how.exit }) : undefined;
    const out = run();
    void Promise.resolve(out)
      .then(() => tick())
      .then(() => play?.());
    return out;
  }

  // 끌어 옮기기

  function ongrip(b: Block, e: PointerEvent): void {
    if (e.button !== 0 || !body) return;
    dragged = false;
    const ids = group(b.id);
    if (ids.length === 1) range = null;
    dragBlock(e, body, ids, {
      onmove: (d) => {
        dragged = true;
        drop = d;
      },
      onend: (after) => {
        drop = null;
        if (after !== undefined) moving(() => editor.place(ids, landing(after)));
      },
    });
  }

  function onclick(e: MouseEvent): void {
    const grip = (e.target as Element).closest?.('.grip');
    const id = grip?.closest<HTMLElement>('[data-block]')?.dataset.block;
    if (!id) return;
    // 끌고 난 뒤의 누름은 메뉴를 열지 않는다
    if (!dragged) open = open?.what === 'block' && open.id === id ? null : { what: 'block', id, ids: group(id) };
    dragged = false;
  }

  // 꾹 누르기와 사진도 PDF 도 아닌 파일의 누름은 누른 자리에 블럭 메뉴를 띄운다

  /** 꾹 누른 것. 페이지 링크면 page, 글 속 파일이면 file 이 있고, 글 속 조각이면 그 조각이 있다 */
  interface Held {
    page?: string;
    file?: string;
    atom?: HTMLElement;
  }

  function heldAt(t: Element): { what: Held; el: HTMLElement } | null {
    const row = t.closest<HTMLElement>('[data-block]');
    const b = row?.dataset.block ? editor.get(row.dataset.block) : undefined;
    if (!row || !b || b.t === 'table' || t.closest('.grip, .pull, .pop')) return null;
    const atom = t.closest<HTMLElement>('.atom');
    if (atom) {
      const p = dom.atomOf(atom);
      if (typeof p !== 'object') return null;
      if ('page' in p) return { what: { page: p.page, atom }, el: atom };
      if ('file' in p) return { what: { file: p.file, atom }, el: atom };
      return null;
    }
    if (b.t === 'page' || b.t === 'pageref') return { what: { page: b.page }, el: row };
    if (b.t === 'file') return { what: {}, el: row };
    // 코드는 띠와 둘레, 쓰고 있지 않은 글 어디를 눌러도 된다
    if (b.t === 'code') return { what: {}, el: row };
    return null;
  }

  function onhold(press: Press<Held>): void {
    const id = press.el.closest<HTMLElement>('[data-block]')?.dataset.block;
    if (id) open = { what: 'block', id, ids: [id], held: press };
  }

  /** 사진도 PDF 도 아닌 파일은 누르면 받지 않고 메뉴를 띄운다. 파일 칸의 받기보다 먼저 받는다 */
  function onfileclick(e: MouseEvent): boolean {
    if (viewport.desktop || e.button !== 0) return false;
    const t = e.target as Element;
    if (!t.closest('.file a.main[download]')) return false;
    const got = heldAt(t);
    if (!got) return false;
    e.preventDefault();
    onhold({ ...got, point: pointIn(got.el, e.clientX, e.clientY) });
    return true;
  }

  // 메뉴에 받기가 있으면 미리 읽어 둔다
  $effect(() => {
    if (open?.what !== 'block') return;
    const b = editor.get(open.id);
    const file = open.held?.what.file ?? (b?.t === 'file' && open.ids.length === 1 ? b.file : undefined);
    const meta = file !== undefined ? own(editor.page.files, file) : undefined;
    if (file !== undefined && meta) untrack(() => prepare(file, meta.name));
  });

  function heldItems(id: string, held: Held): MenuItem[] {
    if (held.page !== undefined) return [{ id: 'go', label: '열기', icon: 'arrow-square-out' }];
    const meta = held.file !== undefined ? own(editor.page.files, held.file) : undefined;
    if (meta) {
      const see: MenuItem[] = isImage(meta) ? [{ id: 'see', label: '보기', icon: 'eye' }] : opensInline(meta) ? [{ id: 'see', label: '새 창에서 열기', icon: 'eye' }] : [];
      return [...see, { id: 'keep', label: '받기', icon: 'download-simple' }];
    }
    const b = editor.get(id);
    return b?.t === 'file' && b.as === 'thumb' && !viewport.desktop ? [{ id: 'size', label: '크기 조절', icon: 'arrows-out-line-horizontal' }] : [];
  }

  function pickHeld(id: string, held: Held, what: string): boolean {
    if (what === 'go' && held.page !== undefined) router.go({ name: 'page', id: held.page });
    else if (what === 'size') sizing = id;
    else if (what === 'see' && held.file !== undefined) {
      const meta = own(editor.page.files, held.file);
      const el = held.atom?.querySelector<HTMLElement>('[data-file]');
      if (meta && isImage(meta) && el) viewer.from(el);
      else window.open(fileUrl(held.file), '_blank', 'noopener,noreferrer');
    } else if (what === 'keep' && held.file !== undefined) {
      const meta = own(editor.page.files, held.file);
      if (meta) saveFile(held.file, meta.name);
    } else if (what === 'remove' && held.atom) cutAtom(id, held.atom);
    else return false;
    open = null;
    return true;
  }

  /** 글 속 조각 하나만 글에서 뺀다 */
  function cutAtom(id: string, atom: HTMLElement): void {
    const b = editor.get(id);
    const line = atom.parentElement?.closest<HTMLElement>('.line');
    if (!b || !('c' in b) || !line || !atom.isConnected) return;
    const at = dom.offsetOf(line, atom, 0) - 1;
    // 다시 그려져 자리가 어긋났으면 손대지 않는다
    if (JSON.stringify(slice(b.c, at, at + 1)[0]) !== JSON.stringify(dom.atomOf(atom))) return;
    editor.write(id, splice(b.c, at, at + 1));
  }

  function gripOf(id: string): HTMLElement | undefined {
    return rows[id]?.element()?.querySelector<HTMLElement>('.grip') ?? undefined;
  }

  const icon = $derived(emojiOf(editor.icon) ?? undefined);
</script>

<svelte:document oncopy={oncopy} oncut={oncopy} {onpaste} {ondragover} {ondragleave} {ondrop} />

<svelte:window {onpointerdown} onkeydown={onwindowkey} />

<article>
  <div class="top">
    <button type="button" class="icon" aria-label="아이콘 바꾸기" bind:this={iconEl} onclick={() => (open = open?.what === 'icon' ? null : { what: 'icon' })}><Emoji of={iconOf(editor)} size={56} /></button>
  </div>
  <h1 class="disp">
    <Line
      bind:this={title}
      page={editor.page}
      pieces={titlePieces}
      breaks={false}
      links={false}
      label="제목"
      placeholder="제목 없음"
      onchange={(c) => editor.setTitle(textOf(c))}
      onkey={titleKey}
      onenter={enterTitle}
      onfiles={(got) => addFiles(null, got)}
      onfocus={() => (current = null)}
      oncompose={(on) => (on ? self.hold('title') : self.release('title'))}
    />
  </h1>
  {#if editor.titleConflict !== null}
    <div class="clash"><ConflictChoice mine={editor.title} saved={editor.titleConflict} savedAt={editor.page.at} onpick={(w) => editor.resolveTitle(w)} /></div>
  {/if}
  <!-- 손잡이의 누름을 한곳에서 받는다. 키보드는 손잡이 버튼이 맡는다 -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="body" class:picking role="group" aria-label="본문" tabindex="-1" bind:this={body} {onclick} onclickcapture={(e) => onfileclick(e) && e.stopPropagation()} onkeydown={pickKey} use:hold={{ find: heldAt, onhold }}>
    {#each editor.blocks as b, i (b.id)}
      {#if !hidden.has(b.id)}
      {@const depth = marks[i]?.depth ?? 0}
      <BlockEdit
        bind:this={rows[b.id]}
        {editor}
        page={editor.page}
        block={b}
        {depth}
        marker={marks[i]?.marker ?? ''}
        open={prefs.opened.has(b.id)}
        hollow={(marks[i + 1]?.depth ?? -1) <= depth}
        conflict={editor.conflicts.get(b.id)}
        current={current === b.id}
        picked={chosen.includes(b.id)}
        moving={drop?.ids.includes(b.id) ?? false}
        lifted={(drop?.touch && drop.ids.includes(b.id)) ?? false}
        onwrite={(c) => editor.write(b.id, c)}
        oncheck={() => editor.toggle(b.id)}
        onkey={(e, at) => onkey(b, e, at)}
        onenter={(at) => enter(b, at)}
        ontyped={(at) => ontyped(b, at)}
        onmoved={(at) => onmoved(b, at)}
        onpaste={(text, at, html) => paste(b.id, text, at, html)}
        onfiles={(got) => addFiles(b.id, got)}
        onshow={(as) => editor.showAs(b.id, as)}
        onresize={(w) => editor.resize(b.id, w)}
        sizing={sizing === b.id}
        onsized={() => (sizing = null)}
        onremove={() => void remove([b.id])}
        onfocus={() => {
          current = b.id;
          range = null;
          if (slash && slash.id !== b.id) slash = null;
        }}
        onblur={() => {
          self.writing = null;
          if (b.id === fresh) leftFresh(b.id);
        }}
        oncompose={(on) => (on ? self.hold(b.id) : self.release(b.id))}
        onremind={(at, el) => (open = open?.what === 'when' && open.el === el ? null : { what: 'when', id: b.id, at, el })}
        onask={() => void askAi(b.id)}
        onblockkey={(e, where) => onblockkey(b, e, where)}
        ongrip={(e) => ongrip(b, e)}
        onleave={(by) => leaveTable(b, by)}
        onundo={isUndo}
        onresolve={(w) => void go(editor.resolve(b.id, w))}
        ontab={(by) => tab(group(b.id), by)}
        onfold={() => fold(b.id)}
        oninside={() => inside(b.id)}
        onlang={(lang) => editor.setLang(b.id, lang)}
        onbreak={() => void go(editor.codeLeave(b.id))}
      />
      {/if}
    {/each}
    {#if drop}<div class="drop" style:top="{drop.y}px"></div>{/if}
  </div>
  <button type="button" class="rest" tabindex="-1" aria-label="아래에 이어서 쓰기" onclick={writeBelow}></button>
</article>

{#if slash?.mark === ':' && rows[slash.id]?.element()}
  <Popover label="글 속 아이콘" anchor={rows[slash.id]?.element() as HTMLElement} point={markRect} focus={false} width={384} onclose={() => (slash = null)}>
    <div class="pad"><IconGrid bind:this={iconGrid} {icons} label="글 속 아이콘" onpick={pickIcon} /></div>
  </Popover>
{:else if slash && rows[slash.id]?.element()}
  {@const label = slash.mark === '/' ? '블럭 종류' : '부를 사용자'}
  <Popover {label} anchor={rows[slash.id]?.element() as HTMLElement} point={markRect} focus={false} width={300} onclose={() => (slash = null)}>
    <Menu bind:this={menu} {label} {items} empty="찾는 것이 없어요." onpick={pickSlash} onclose={() => (slash = null)} />
  </Popover>
{:else if open?.what === 'icon' && iconEl}
  <Popover label="페이지 아이콘" anchor={iconEl} width={400} onclose={() => (open = null)}>
    <div class="pad"><IconPicker value={icon} onpick={(i) => editor.setIcon(i)} /></div>
  </Popover>
{:else if open?.what === 'block' && open.turn && (open.held ? rows[open.id]?.element() : gripOf(open.id))}
  {@const id = open.id}
  {@const held = open.held}
  <Popover label="바꾸기" anchor={(held ? rows[id]?.element() : gripOf(id)) as HTMLElement} point={held?.point} loose={held !== undefined} width={260} onclose={() => (open = null)}>
    <Menu label="바꾸기" items={turnItems(id)} focus onpick={(what) => turn(id, what)} onclose={() => (open = null)} />
  </Popover>
{:else if open?.what === 'block' && open.held && rows[open.id]?.element()}
  {@const id = open.id}
  {@const ids = open.ids}
  {@const held = open.held}
  {#key held}
    <Popover label="블럭 메뉴" anchor={rows[id]?.element() as HTMLElement} point={held.point} loose mark={held.el} width={280} onclose={() => (open = null)}>
      <BlockMenu focus own={[...heldItems(id, held.what), ...fileItems(id, ids)]} onpick={(what) => pickHeld(id, held.what, what) || pickBlock(id, ids, what)} onclose={() => (open = null)} />
    </Popover>
  {/key}
{:else if open?.what === 'block' && gripOf(open.id)}
  {@const id = open.id}
  {@const ids = open.ids}
  {#key id}
    <Popover label="블럭 메뉴" anchor={gripOf(id) as HTMLElement} width={280} onclose={() => (open = null)}>
      <BlockMenu focus own={fileItems(id, ids)} onpick={(what) => pickBlock(id, ids, what)} onclose={() => (open = null)} />
    </Popover>
  {/key}
{:else if open?.what === 'send' && rows[open.id]?.element()}
  {@const id = open.id}
  {@const ids = open.ids}
  {@const inner = editor.blocks.flatMap((b) => (b.t === 'page' && ids.includes(b.id) ? [b.page] : []))}
  <PagePicker label="옮길 페이지" anchor={rows[id]?.element() as HTMLElement} except={editor.id} without={inner} onpick={(p) => void send(ids, p)} onclose={() => (open = null)} />
{:else if open?.what === 'ref' && rows[open.id]?.element()}
  <PagePicker label="참조할 페이지" anchor={rows[open.id]?.element() as HTMLElement} except={editor.id} onpick={pickRef} onclose={closeRef} />
{:else if open?.what === 'remind' && rows[open.id]?.element()}
  <Popover label="리마인더" anchor={rows[open.id]?.element() as HTMLElement} width={360} onclose={closeRef}>
    <ReminderMenu focus onpick={pickRemind} onclose={closeRef} />
  </Popover>
{:else if open?.what === 'when' && remindOf(open.id, open.at) !== undefined}
  {#key open.el}
    <Popover label="리마인더" anchor={open.el} width={360} onclose={() => (open = null)}>
      <ReminderMenu focus value={remindOf(open.id, open.at)} onpick={pickRemind} onremove={() => pickRemind(null)} onclose={() => (open = null)} />
    </Popover>
  {/key}
{:else if open?.what === 'file' && rows[open.id]?.element()}
  <FilePicker anchor={rows[open.id]?.element() as HTMLElement} onpick={pickFile} onclose={closeRef} />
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
  .body { position: relative; z-index: 0; outline: none; margin-top: 26px; font-size: var(--fs-body); }
  .picking { user-select: none; -webkit-user-select: none; }
  .drop { position: absolute; left: 0; right: 0; height: 3px; margin-top: -1.5px; border-radius: 2px; background: var(--acc); pointer-events: none; transition: top var(--t-fast) var(--ease); animation: show var(--t-fast) var(--ease); }
  @keyframes show { from { opacity: 0; } }
  .rest { display: block; width: 100%; min-height: 34vh; cursor: text; }
  .rest:focus-visible { outline: none; }
  .pad { padding: 6px; }
  /* 꾹 누르면 앱의 메뉴가 뜨는 자리. 기기의 링크와 이미지 메뉴는 띄우지 않는다 */
  @media (hover: none) {
    .body :global(.atom), .body :global(.blk.file), .body :global(.blk.page), .body :global(.blk.pageref), .body :global(.blk.code .codebox) { -webkit-touch-callout: none; }
    .body :global(.blk.file), .body :global(.blk.page), .body :global(.blk.pageref) { -webkit-user-select: none; user-select: none; }
  }
</style>
