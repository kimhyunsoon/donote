import type { Piece } from '../lib/page';
import { clean, lengthOf, marksOf, slice, styled, textIn, textOf, tidy, type Mark } from '../lib/pieces';

// 글 칸의 DOM. 글자는 텍스트 노드, 나머지 조각은 고칠 수 없는 span 하나다.
// 서식 있는 글자는 텍스트 노드를 code(글 속 코드)와 strong(굵게)으로 감싼다. 읽을 때는 조상의 태그로 서식을 정한다.
// 끝이 줄바꿈이거나 비었거나 조각이면 마지막에 br 을 두어 커서가 설 자리를 만든다.
// 조각이 붙어 있으면 사이에 폭 없는 글자 하나를 둔다. 두 span 의 경계에 선 커서를 파이어폭스가 엉뚱한 곳에 그린다.
// 이 글자는 읽을 때 빠진다(clean)

const GAP = '\ufeff';

const atoms = new WeakMap<Node, Piece>();

export type Draw = (piece: Exclude<Piece, string | { s: string }>) => HTMLElement;

/** 서식 있는 글자의 DOM */
export function styledNode(text: string, marks: readonly Mark[]): Node {
  let node: Node = document.createTextNode(text);
  if (marks.includes('code')) {
    const el = document.createElement('code');
    el.append(node);
    node = el;
  }
  if (marks.includes('b')) {
    const el = document.createElement('strong');
    el.append(node);
    node = el;
  }
  return node;
}

export function render(root: HTMLElement, pieces: readonly Piece[], draw: Draw): void {
  const nodes: Node[] = pieces.flatMap((p, i) => {
    if (typeof p === 'string') return [document.createTextNode(p)];
    if ('s' in p) return [styledNode(p.s, marksOf(p))];
    const el = draw(p);
    el.contentEditable = 'false';
    atoms.set(el, p);
    const prev = pieces[i - 1];
    return prev !== undefined && textIn(prev) === null ? [document.createTextNode(GAP), el] : [el];
  });
  root.replaceChildren(...nodes);
  addTail(root);
}

/** 코드의 글 칸. html 은 강조한 모양이고 글자는 text 와 같다 */
export function renderCode(root: HTMLElement, text: string, html: string | null): void {
  if (html === null) root.replaceChildren(...(text === '' ? [] : [document.createTextNode(text)]));
  else root.innerHTML = html;
  addTail(root);
}

export function atomOf(node: Node): Piece | undefined {
  return atoms.get(node);
}

export function addTail(root: HTMLElement): void {
  const last = root.lastChild;
  if (last instanceof HTMLBRElement) return;
  if (last instanceof Text && last.data !== '' && !last.data.endsWith('\n')) return;
  root.append(document.createElement('br'));
}

/** 화면에 있는 글. 브라우저가 넣은 모양도 글자로 읽는다 */
export function read(root: HTMLElement): Piece[] {
  const out: Piece[] = [];
  visit(root, root, (piece) => out.push(piece));
  return tidy(out.map((p) => {
    const text = textIn(p);
    return text === null ? p : styled(clean(text), marksOf(p));
  }));
}

/** 이 텍스트 노드에 입힌 서식. 브라우저가 넣은 b 도 굵게로 읽는다 */
function marksAt(root: HTMLElement, node: Node): Mark[] {
  const out = new Set<Mark>();
  for (let n = node.parentNode; n && n !== root; n = n.parentNode) {
    if (!(n instanceof HTMLElement)) continue;
    if (n.tagName === 'STRONG' || n.tagName === 'B') out.add('b');
    else if (n.tagName === 'CODE') out.add('code');
  }
  return [...out];
}

function visit(root: HTMLElement, node: Node, add: (piece: Piece, node: Node) => void): void {
  for (const child of node.childNodes) {
    const atom = atoms.get(child);
    if (atom !== undefined) add(atom, child);
    else if (child instanceof Text) add(styled(child.data, marksAt(root, child)), child);
    else if (child instanceof HTMLBRElement) {
      if (child !== root.lastChild) add('\n', child);
    } else visit(root, child, add);
  }
}

/** 이 자리가 글에서 몇 번째인지 */
export function offsetOf(root: HTMLElement, node: Node, offset: number): number {
  // 조각 안은 조각의 뒤로 본다
  for (let n: Node | null = node; n && n !== root; n = n.parentNode) {
    if (atoms.has(n) && n.parentNode) {
      const at = [...n.parentNode.childNodes].indexOf(n as ChildNode);
      return offsetOf(root, n.parentNode, at + 1);
    }
  }
  const range = document.createRange();
  range.selectNodeContents(root);
  range.setEnd(node, offset);
  let total = 0;
  let done = false;
  visit(root, root, (piece, n) => {
    if (done) return;
    if (n === node && n instanceof Text) {
      total += clean(n.data.slice(0, offset)).length;
      done = true;
    } else if (range.comparePoint(n.parentNode as Node, [...(n.parentNode as Node).childNodes].indexOf(n as ChildNode) + 1) <= 0) {
      const text = textIn(piece);
      total += text === null ? 1 : clean(text).length;
    } else done = true;
  });
  return total;
}

export interface Span {
  from: number;
  to: number;
}

/** 이 글 칸 안의 선택. 다른 곳을 보고 있으면 null */
export function selection(root: HTMLElement): Span | null {
  const s = getSelection();
  if (!s || s.rangeCount === 0) return null;
  const r = s.getRangeAt(0);
  if (!root.contains(r.startContainer) || !root.contains(r.endContainer)) return null;
  return { from: offsetOf(root, r.startContainer, r.startOffset), to: offsetOf(root, r.endContainer, r.endOffset) };
}

function place(root: HTMLElement, at: number): [Node, number] {
  let left = at;
  let found: [Node, number] | null = null;
  visit(root, root, (piece, n) => {
    if (found) return;
    if (n instanceof Text) {
      const shown = clean(n.data).length;
      if (left <= shown) found = [n, domOffset(n.data, left)];
      else left -= shown;
      return;
    }
    const parent = n.parentNode as Node;
    const index = [...parent.childNodes].indexOf(n as ChildNode);
    // 조각 뒤에 글자가 이어지면 그 글자의 앞에 선다
    if (left === 0) found = [parent, index];
    else if (left === 1 && !(n.nextSibling instanceof Text)) found = [parent, index + 1];
    else left -= textIn(piece)?.length ?? 1;
  });
  if (found) return found;
  const tail = root.lastChild;
  const end = root.childNodes.length - (tail instanceof HTMLBRElement ? 1 : 0);
  return [root, end];
}

/** 읽는 글의 이 자리가 텍스트 노드에서 몇 번째인지. 빠지는 글자는 건너뛴다 */
function domOffset(data: string, at: number): number {
  let count = 0;
  for (let i = 0; i < data.length; i++) {
    if (count === at) return i;
    if (clean(data[i] as string) !== '') count += 1;
  }
  return data.length;
}

export function select(root: HTMLElement, from: number, to = from): void {
  const s = getSelection();
  if (!s) return;
  const [a, x] = place(root, from);
  const [b, y] = from === to ? [a, x] : place(root, to);
  s.setBaseAndExtent(a, x, b, y);
}

export function rangeOf(root: HTMLElement, from: number, to: number): Range {
  const r = document.createRange();
  r.setStart(...place(root, from));
  r.setEnd(...place(root, to));
  return r;
}

/** at 자리 글자의 자리. 그릴 수 없으면 null */
export function charRect(root: HTMLElement, at: number): DOMRect | null {
  try {
    const r = rangeOf(root, at, at + 1).getBoundingClientRect();
    return r.height ? r : null;
  } catch {
    return null;
  }
}

export function rangeAt(root: HTMLElement, at: number): Range {
  const r = document.createRange();
  const [n, i] = place(root, at);
  r.setStart(n, i);
  r.collapse(true);
  return r;
}

/** 이 자리의 화면 좌표. 빈 줄에서는 글 칸의 왼쪽이다 */
export function rectAt(root: HTMLElement, at: number): DOMRect {
  const pieces = read(root);
  const total = lengthOf(pieces);
  const r = rangeAt(root, at);
  const line = parseFloat(getComputedStyle(root).lineHeight) || 24;
  const box = root.getBoundingClientRect();
  // 앞 글자의 뒤에 붙는다. 앞이 줄바꿈이면 다음 줄의 처음이다(파이어폭스는 이 자리를 앞 줄의 끝으로 잰다)
  const before = at > 0 ? textOf(slice(pieces, at - 1, at)) : '';
  const own = [...r.getClientRects()].at(-1);
  if (own && own.height > 0 && before !== '\n') return own;
  if (before !== '' && before !== '\n') {
    const [a, x] = place(root, at - 1);
    const [b, y] = place(root, at);
    r.setStart(a, x);
    r.setEnd(b, y);
    const last = [...r.getClientRects()].filter((c) => c.height > 0).at(-1);
    if (last) return new DOMRect(last.right, last.top, 0, last.height);
  }
  if (at === 0) return new DOMRect(box.left, box.top, 0, line);
  if (at === total) return new DOMRect(box.left, box.bottom - line, 0, line);
  const next = rangeAt(root, at);
  next.setEnd(...place(root, at + 1));
  const first = [...next.getClientRects()].find((c) => c.height > 0);
  return first ? new DOMRect(first.left, first.top, 0, first.height) : new DOMRect(box.left, box.bottom - line, 0, line);
}

/** 커서가 첫 줄(마지막 줄)에 있는지 */
export function atEdge(root: HTMLElement, at: number, side: 'top' | 'bottom'): boolean {
  const here = rectAt(root, at);
  const other = rectAt(root, side === 'top' ? 0 : lengthOf(read(root)));
  return Math.abs(here.top + here.height / 2 - (other.top + other.height / 2)) < Math.max(here.height, other.height) / 2;
}

/** 첫 줄(마지막 줄)에서 이 가로 좌표에 가장 가까운 자리 */
export function offsetNear(root: HTMLElement, x: number, side: 'top' | 'bottom'): number {
  const total = lengthOf(read(root));
  const edge = side === 'top' ? 0 : total;
  let best = edge;
  let gap = Infinity;
  const step = side === 'top' ? 1 : -1;
  for (let i = edge; i >= 0 && i <= total; i += step) {
    if (!atEdge(root, i, side)) break;
    const d = Math.abs(rectAt(root, i).left - x);
    if (d < gap) [best, gap] = [i, d];
  }
  return best;
}
