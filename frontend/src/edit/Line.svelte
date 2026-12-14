<script lang="ts">
  import { mount, unmount, untrack } from 'svelte';
  import { linksIn, type Link } from '../lib/links';
  import { highlight } from '../lib/code.svelte';
  import { incoming, isTextFirst, type Incoming } from '../lib/incoming';
  import { own, titleOf, type Page, type Piece } from '../lib/page';
  import { clean, follow, hasMark, isStyled, oneLine, samePieces, setMark, slice, splice, textOf, type Mark } from '../lib/pieces';
  import { keyboardUp, typing } from '../lib/visual-viewport';
  import { users } from '../stores/users.svelte';
  import { piecesFor, plain, rememberPieces } from './clipboard';
  import Pieces from '../parts/Pieces.svelte';
  import * as dom from './dom';
  import { HOLD, WOBBLE } from './drag';
  import { paintLinks } from './link-paint';

  interface Props {
    page: Pick<Page, 'pages' | 'files' | 'users'>;
    pieces: readonly Piece[];
    /** 줄바꿈을 넣을 수 있는지 */
    breaks: boolean;
    /** 주소를 누르면 열지 */
    links?: boolean;
    label: string;
    placeholder?: string;
    readonly?: boolean;
    el?: HTMLElement;
    onchange: (pieces: Piece[]) => void;
    /** 조합 중이 아닐 때 눌린 키. 쓴 키면 preventDefault 한다 */
    onkey?: (e: KeyboardEvent, at: dom.Span) => void;
    onenter?: (at: dom.Span) => void;
    /** 조합이 아닌 글자를 넣은 뒤의 커서 자리 */
    ontyped?: (at: number) => void;
    /** 글이나 커서가 바뀐 뒤. 조합 중에도 부른다 */
    onmoved?: (at: number) => void;
    /** 붙여 넣은 글과 같은 내용의 HTML(없으면 빈 글) */
    onpaste?: (text: string, at: dom.Span, html: string) => void;
    /** 파일을 붙여 넣었다 */
    onfiles?: (got: Incoming) => void;
    onfocus?: () => void;
    onblur?: () => void;
    /** 글 사이의 리마인더를 눌렀다 */
    onremind?: (at: number, when: string, el: HTMLElement) => void;
    /** 조합을 시작하거나 끝낸 뒤 */
    oncompose?: (on: boolean) => void;
    /** Tab 과 Shift+Tab. 있으면 초점을 옮기지 않고, 조합 중이면 조합이 끝난 뒤에 부른다 */
    ontab?: (by: -1 | 1) => void;
    /** 코드의 글 칸. 글자만 쓰고 Tab 은 공백을 넣고 뺀다 */
    code?: boolean;
    /** 코드의 언어 */
    lang?: string;
    /** Shift+Enter. 없으면 줄바꿈이다 */
    onbreak?: (at: dom.Span) => void;
  }
  let {
    page, pieces, breaks, links = true, label, placeholder = '', readonly = false, el = $bindable(), onchange, onkey, onenter, ontyped, onmoved, onpaste, onfiles, onfocus, onblur, onremind, oncompose, ontab, code = false, lang, onbreak,
  }: Props = $props();

  let composing = false;
  /** 조합 중에 누른 Tab */
  let tabbed: -1 | 1 | 0 = 0;
  let shown: readonly Piece[] | null = null;
  let names = '';
  let mounted: Record<string, unknown>[] = [];
  let empty = $state(true);
  let found: { link: Link; range: Range }[] = [];
  let over = $state(false);
  /** 쓰는 동안 강조를 다시 입히는 때 */
  let repaint: ReturnType<typeof setTimeout> | undefined;
  /** 쓰고 멈춘 뒤 강조를 다시 입히기까지(ms) */
  const SETTLE = 400;

  function relink(): void {
    if (!el) return;
    const root = el;
    const list = links ? linksIn(textOf(dom.read(root))) : [];
    const next = list.map((link) => ({ link, range: dom.rangeOf(root, link.from, link.to) }));
    paintLinks(found.map((f) => f.range), next.map((f) => f.range));
    found = next;
    if (next.length === 0) over = false;
  }

  function linkAt(e: { clientX: number; clientY: number }): Link | undefined {
    const hit = (r: DOMRect): boolean => e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;
    return found.find((f) => [...f.range.getClientRects()].some(hit))?.link;
  }

  function onclick(e: MouseEvent): void {
    const atom = (e.target as Element).closest<HTMLElement>('.atom');
    const piece = atom ? dom.atomOf(atom) : undefined;
    if (el && onremind && atom?.parentNode && e.button === 0 && !composing && typeof piece === 'object' && 'remind' in piece) {
      onremind(dom.offsetOf(el, atom, 0) - 1, piece.remind, atom);
      return;
    }
    // 글을 고르던 중이면 열지 않는다
    if (e.button !== 0 || e.detail !== 1 || e.shiftKey || composing || getSelection()?.isCollapsed === false) return;
    const link = linkAt(e);
    if (link) window.open(link.href, '_blank', 'noopener,noreferrer');
  }

  // iOS 는 화면 자판이 떠 있을 때 다른 글 칸을 누르면 그 칸을 보이는 영역 가운데로 옮겼다가 돌아와 화면이 흔들린다.
  // 그런 짧은 누름은 기기에 넘기지 않고 누른 자리에 직접 커서를 둔다.
  // 조각과 링크, 꾹 누르기, 이미 쓰고 있는 칸 안의 누름은 기기에 맡긴다.
  // 가로챈 누름 바로 뒤에 같은 자리를 다시 누르면 기기는 두 번 누른 줄 모르므로 그 낱말을 직접 고른다
  const webkit = typeof window !== 'undefined' && 'ongesturestart' in window;
  /** 두 번 누르기로 보는 사이(ms)와 거리(px) */
  const TWICE = 350;
  const NEAR = 24;
  let press: { x: number; y: number; at: number } | null = null;
  let placed: { x: number; y: number; at: number } | null = null;

  function pickWord(): void {
    const s = getSelection();
    if (!s?.rangeCount) return;
    s.modify('move', 'forward', 'word');
    s.modify('extend', 'backward', 'word');
  }

  function ontouchstart(e: TouchEvent): void {
    const t = e.touches[0];
    press = webkit && e.touches.length === 1 && t ? { x: t.clientX, y: t.clientY, at: performance.now() } : null;
  }

  function ontouchmove(e: TouchEvent): void {
    const t = e.touches[0];
    if (press && (!t || Math.hypot(t.clientX - press.x, t.clientY - press.y) > WOBBLE)) press = null;
  }

  function ontouchend(e: TouchEvent): void {
    const p = press;
    press = null;
    const t = e.changedTouches[0];
    if (!p || !t || !el || readonly || !e.cancelable || performance.now() - p.at >= HOLD) return;
    const last = placed;
    placed = null;
    if (document.activeElement === el) {
      if (last && performance.now() - last.at < TWICE && Math.hypot(t.clientX - last.x, t.clientY - last.y) < NEAR && getSelection()?.isCollapsed) {
        e.preventDefault();
        pickWord();
      }
      return;
    }
    if (!typing(document.activeElement) || !keyboardUp()) return;
    if ((e.target as Element).closest?.('.atom') || linkAt(t)) return;
    const range = document.caretRangeFromPoint?.(t.clientX, t.clientY);
    const at = range?.startContainer;
    const host = at?.nodeType === Node.ELEMENT_NODE ? (at as Element) : at?.parentElement;
    if (!range || !at || !el.contains(at) || host?.closest('.atom')) return;
    e.preventDefault();
    el.focus({ preventScroll: true });
    const s = getSelection();
    s?.removeAllRanges();
    s?.addRange(range);
    placed = { x: t.clientX, y: t.clientY, at: performance.now() };
  }

  // 조각에 보이는 이름. 이름이 바뀌면 다시 그린다
  const wanted = $derived(
    pieces
      .map((p) => {
        if (typeof p === 'string' || 's' in p) return '';
        if ('page' in p) return JSON.stringify(own(page.pages, p.page) ?? null);
        if ('child' in p) return JSON.stringify(own(page.pages, p.child) ?? null);
        if ('file' in p) return JSON.stringify(own(page.files, p.file) ?? null);
        if ('user' in p) return users.name(page.users, p.user) ?? '';
        if ('icon' in p) return p.icon;
        if ('memory' in p) return p.memory;
        return 'up' in p ? p.up : p.remind;
      })
      .join('\n') + (code ? `\n${lang ?? ''} ${highlight.has(lang)}` : ''),
  );

  function drop(): void {
    for (const m of mounted) void unmount(m);
    mounted = [];
  }

  function draw(p: Exclude<Piece, string>): HTMLElement {
    const host = document.createElement('span');
    host.className = 'atom';
    // 조각의 이름은 글 칸이 다시 그릴 때만 바뀐다. 조합 중에 옆 DOM 이 바뀌지 않게 한다
    const named = 'user' in p ? { ...page, users: { ...page.users, [p.user]: users.name(page.users, p.user) ?? '' } } : page;
    mounted.push(mount(Pieces, { target: host, props: { page: named as Page, pieces: [p], live: false } }));
    return host;
  }

  /** 글 칸의 DOM 을 다시 그린다. 코드는 강조를 입힌다 */
  function render(root: HTMLElement, list: readonly Piece[]): void {
    drop();
    if (!code) return dom.render(root, list, draw);
    const text = textOf(list);
    dom.renderCode(root, text, highlight.html(lang, text));
  }

  function paint(): void {
    if (!el) return;
    clearTimeout(repaint);
    const at = document.activeElement === el ? dom.selection(el) : null;
    const before = at ? textOf(dom.read(el)) : '';
    render(el, pieces);
    shown = pieces;
    names = wanted;
    empty = pieces.length === 0;
    relink();
    if (at) {
      const now = textOf(pieces);
      dom.select(el, follow(before, now, at.from), follow(before, now, at.to));
    }
  }

  function sync(): void {
    if (!el || composing) return;
    if (shown !== null && names === wanted && (shown === pieces || samePieces(shown, pieces))) {
      shown = pieces;
      return;
    }
    paint();
  }

  $effect(() => {
    void pieces;
    void wanted;
    if (el) untrack(sync);
  });

  $effect(() => () => {
    clearTimeout(repaint);
    drop();
    paintLinks(found.map((f) => f.range), []);
    found = [];
    composed();
  });

  // 조합이 끝났다고 알린다
  let told = false;
  function composed(): void {
    if (told) {
      told = false;
      oncompose?.(false);
    }
    const by = tabbed;
    tabbed = 0;
    if (by !== 0) tab(by);
  }

  function compose(): void {
    composing = true;
    if (told) return;
    told = true;
    oncompose?.(true);
  }

  function changed(): void {
    if (!el) return;
    if (!composing) dom.addTail(el);
    const next = dom.read(el);
    empty = next.length === 0;
    relink();
    if (shown && samePieces(shown, next)) return;
    shown = next;
    onchange(next);
    if (code && highlight.has(lang)) refresh(SETTLE);
  }

  /** 쓰던 글이 저장된 글과 같으면 강조를 다시 입힌다 */
  function refresh(after: number): void {
    clearTimeout(repaint);
    repaint = setTimeout(() => {
      if (!composing && el && samePieces(pieces, dom.read(el))) paint();
    }, after);
  }

  function caret(): number {
    return (el && dom.selection(el)?.to) ?? 0;
  }

  /** 커서를 둔다. 음수는 끝에서부터 센다 */
  export function focus(at = 0, to = at): void {
    if (!el) return;
    sync();
    const end = textOf(dom.read(el)).length;
    const fit = (n: number): number => Math.max(0, Math.min(end, n < 0 ? end + 1 + n : n));
    el.focus({ preventScroll: true });
    dom.select(el, fit(at), fit(to));
    el.scrollIntoView({ block: 'nearest' });
  }

  /** 글을 바꾸고 커서를 둔다 */
  function replace(at: dom.Span, put: Piece[], caretAt: number, caretTo = caretAt): void {
    if (!el) return;
    const next = splice(dom.read(el), at.from, at.to, put);
    render(el, next);
    shown = next;
    empty = next.length === 0;
    relink();
    dom.select(el, caretAt, caretTo);
    onchange(next);
  }

  /** 코드의 Tab 은 커서 자리에 공백 4칸, Shift+Tab 과 여러 줄은 고른 줄마다 앞의 공백을 넣고 뺀다 */
  function indentCode(by: -1 | 1): void {
    const at = el && dom.selection(el);
    if (!el || !at || readonly) return;
    const text = textOf(dom.read(el));
    if (by > 0 && !text.slice(at.from, at.to).includes('\n')) {
      replace(at, [TAB], at.from + TAB.length);
      onmoved?.(caret());
      return;
    }
    const head = text.lastIndexOf('\n', at.from - 1) + 1;
    // 다음 줄의 맨 앞에서 끝난 선택은 그 줄을 넣지 않는다
    const end = at.to > at.from && text[at.to - 1] === '\n' ? at.to - 1 : at.to;
    const stop = text.indexOf('\n', end) < 0 ? text.length : text.indexOf('\n', end);
    const lines = text.slice(head, stop).split('\n');
    const cut = (line: string): number => (by > 0 ? 0 : Math.min(TAB.length, line.length - line.replace(/^ +/, '').length));
    if (by < 0 && lines.every((l) => cut(l) === 0)) return;
    const moved = (p: number): number => {
      let out = p;
      let start = head;
      for (const line of lines) {
        if (p < start) break;
        out += by > 0 ? TAB.length : -Math.min(cut(line), p - start);
        start += line.length + 1;
      }
      return out;
    };
    const next = lines.map((l) => (by > 0 ? TAB + l : l.slice(cut(l)))).join('\n');
    replace({ from: head, to: stop }, [next], moved(at.from), moved(at.to));
    onmoved?.(caret());
  }

  function tab(by: -1 | 1): void {
    if (code) indentCode(by);
    else ontab?.(by);
  }

  export function insert(at: dom.Span, put: readonly Piece[]): void {
    replace(at, [...put], at.from + textOf(put).length);
    onmoved?.(caret());
  }

  function onbeforeinput(e: InputEvent): void {
    if (readonly) return e.preventDefault();
    const busy = composing || e.isComposing;
    const t = e.inputType;
    if (t === 'insertParagraph' || t === 'insertLineBreak') {
      e.preventDefault();
      const at = el && dom.selection(el);
      if (busy || !at) return;
      if (t === 'insertParagraph') onenter?.(at);
      else if (onbreak) onbreak(at);
      else if (breaks) insert(at, ['\n']);
    } else if (t.startsWith('format') || t.startsWith('history') || t === 'insertFromDrop' || t === 'insertFromPaste') {
      e.preventDefault();
    }
  }

  function oninput(e: Event): void {
    const type = (e as InputEvent).inputType ?? '';
    const busy = composing || (e as InputEvent).isComposing;
    changed();
    if (!busy && type.startsWith('insert')) ontyped?.(caret());
    onmoved?.(caret());
  }

  const TAB = '    ';

  // 마지막 글자의 input 은 크롬에서 조합이 끝나기 전에, 파이어폭스에서 끝난 뒤에 온다.
  // 모바일 자판은 '/' 같은 기호도 조합으로 넣으므로 조합으로 넣은 글자도 끝난 뒤에 알린다
  function settle(e: CompositionEvent): void {
    composing = false;
    const typed = e.data !== '';
    queueMicrotask(() => {
      if (composing) return;
      changed();
      sync();
      if (typed) ontyped?.(caret());
      onmoved?.(caret());
      composed();
    });
  }

  function onkeydown(e: KeyboardEvent): void {
    const busy = composing || e.isComposing || e.keyCode === 229;
    if (e.key === 'Tab' && (ontab || code) && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      const by = e.shiftKey ? -1 : 1;
      if (busy) tabbed = by;
      else tab(by);
      return;
    }
    // 사파리는 조합을 끝내는 키에 229 만 남긴다
    if (busy) return;
    const at = el && dom.selection(el);
    if (!at) return;
    const mark = code ? null : markKey(e);
    if (mark) {
      e.preventDefault();
      if (!readonly && el && at.from !== at.to) {
        const list = dom.read(el);
        const next = setMark(list, at.from, at.to, mark, !hasMark(list, at.from, at.to, mark));
        replace(at, slice(next, at.from, at.to), at.from, at.to);
      }
      return;
    }
    onkey?.(e, at);
    if (e.defaultPrevented) return;
    // 조각 곁에서는 브라우저마다 커서가 멈추거나 조각 여럿을 건너뛰어 직접 한 칸씩 옮긴다
    if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && at.from === at.to && el && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) {
      const left = e.key === 'ArrowLeft';
      if (textOf(dom.read(el))[left ? at.from - 1 : at.from] === '￼') {
        e.preventDefault();
        dom.select(el, left ? at.from - 1 : at.from + 1);
        return;
      }
    }
    // 조각을 지우는 법이 브라우저마다 달라 직접 지운다
    if ((e.key === 'Backspace' || e.key === 'Delete') && at.from === at.to && !e.altKey && !e.metaKey) {
      const from = e.key === 'Backspace' ? at.from - 1 : at.from;
      if (from < 0 || !el || textOf(dom.read(el))[from] !== '￼') return;
      e.preventDefault();
      replace({ from, to: from + 1 }, [], from);
    }
  }

  /** 서식 단축키. 자판 배열과 상관없이 키 자리로 본다(Ctrl+B 굵게, Ctrl+E 와 Ctrl+Shift+C 글 속 코드) */
  function markKey(e: KeyboardEvent): Mark | null {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return null;
    if (e.code === 'KeyB' && !e.shiftKey) return 'b';
    if (e.code === 'KeyE' && !e.shiftKey) return 'code';
    if (e.code === 'KeyC' && e.shiftKey) return 'code';
    return null;
  }

  function onselection(): void {
    if (el && document.activeElement === el && !composing) onmoved?.(caret());
  }

  // 글 속 아이콘은 글자가 없어 :이름: 으로 옮긴다. 붙은 조각 사이의 폭 없는 글자도 빼야 한다. 둘 다 없으면 브라우저에 맡긴다
  function copy(e: ClipboardEvent): void {
    const at = el && dom.selection(el);
    if (!el || !at || at.from === at.to || !e.clipboardData) return;
    const part = slice(dom.read(el), at.from, at.to);
    const atom = (p: Piece | undefined): p is Exclude<Piece, string> => p !== undefined && typeof p !== 'string' && !isStyled(p);
    const text = plain(part, page);
    // 서식은 이 앱에 붙여 넣을 때만 남는다
    if (part.some(isStyled)) rememberPieces(text, part);
    if (!part.some((p, i) => atom(p) && ('icon' in p || atom(part[i + 1])))) return;
    e.preventDefault();
    e.clipboardData.setData('text/plain', text);
    if (e.type === 'cut' && !readonly) replace(at, [], at.from);
  }

  function paste(e: ClipboardEvent): void {
    e.preventDefault();
    const text = clean(e.clipboardData?.getData('text/plain') ?? '');
    const got = incoming(e.clipboardData);
    if (!readonly && onfiles && got.files.length + got.folders.length > 0 && !isTextFirst(text, got)) {
      onfiles(got);
      return;
    }
    const at = el && dom.selection(el);
    if (readonly || !at || text === '') return;
    const kept = code ? null : piecesFor(text);
    if (kept && (breaks || !text.includes('\n'))) return insert(at, kept);
    if (onpaste) onpaste(text, at, e.clipboardData?.getData('text/html') ?? '');
    else insert(at, breaks ? [text] : oneLine([text]));
  }
</script>

<svelte:document onselectionchange={onselection} />

<!-- 안의 글은 edit/dom.ts 가 그린다 -->
<div
  class="line"
  class:empty
  class:over
  class:times={onremind !== undefined}
  class:code
  bind:this={el}
  contenteditable={readonly ? 'false' : 'true'}
  role="textbox"
  tabindex="0"
  aria-label={label}
  aria-multiline={breaks}
  data-placeholder={placeholder}
  spellcheck="false"
  {onbeforeinput}
  {oninput}
  {onkeydown}
  oncompositionstart={compose}
  oncompositionend={settle}
  onpaste={paste}
  oncopy={copy}
  oncut={copy}
  ondrop={(e) => e.preventDefault()}
  {onclick}
  {ontouchstart}
  {ontouchmove}
  {ontouchend}
  ontouchcancel={() => (press = null)}
  onmousemove={(e) => (over = found.length > 0 && linkAt(e) !== undefined)}
  onmouseleave={() => (over = false)}
  onfocus={() => onfocus?.()}
  onblur={() => {
    composing = false;
    changed();
    composed();
    if (code && highlight.has(lang)) refresh(0);
    onblur?.();
  }}
></div>

<style>
  .line { position: relative; min-height: 1.65em; outline: none; white-space: pre-wrap; overflow-wrap: anywhere; caret-color: var(--ink); }
  .line.over { cursor: pointer; }
  .line.times :global(.when) { cursor: pointer; border-radius: var(--rc); transition: background var(--t-fast) var(--ease); }
  @media (hover: hover) {
    .line.times :global(.when:hover) { background: var(--sel); }
  }
  .line.empty::before { content: attr(data-placeholder); position: absolute; color: var(--sub); opacity: 0.75; pointer-events: none; }
  .line :global(.atom) { white-space: normal; }
  /* 코드는 줄을 접지 않고 둘레의 칸이 가로로 스크롤한다 */
  .line.code { white-space: pre; overflow-wrap: normal; tab-size: 4; min-width: 100%; width: max-content; }
</style>
