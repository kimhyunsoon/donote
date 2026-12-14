import { ApiError, api } from '../lib/api';
import {
  allowsBreaks, blank, codeOf, fileBlock, isBlank, isEmpty, isWritten, keyOf, landed, newId, nextShape, ownsDocument, reshape, upsOf, type Shape, type Written,
} from '../lib/blocks';
import { autoName, type ColumnType } from '../lib/columns';
import { MAX_THUMB, MIN_THUMB, thumbWidth, type StoredFile } from '../lib/files';
import type { Kind } from '../lib/kinds';
import { applied, diff, keepUps, merge, pin, rebase, sameBlocks, withhold, type Conflict, type Op } from '../lib/merge';
import { withIcons } from '../lib/icon-text';
import { plain, type Part } from '../edit/clipboard';
import { depthsOf, endOf, MAX_INDENT, withIndent } from '../lib/outline';
import { own, ownedBy, piecesOf, type Block, type CellValue, type Column, type FileBlock, type Page, type PageName, type Piece, type Row, type Table, type TableBlock } from '../lib/page';
import { clean, lengthOf, oneLine, slice, splice, swapRemind, textOf, tidy } from '../lib/pieces';
import { appliedTable, cellKey, cellOf, cellUps, diffTable, fits, mapContent, opChildren, sameTable, setCell, upsIn, withCell, type CellAt, type TableOp } from '../lib/table';
import { clashKey, mergeTable, pinTable, rebaseTable, settleClash, tidyTable, undecided, withholdCell, type Clash, type Clashes } from '../lib/table-merge';
import { network } from './network.svelte';
import { session } from './session.svelte';
import { toast } from './toast.svelte';
import { uploads } from './uploads.svelte';

/** 지금 거는 리마인더의 주인 */
const mine = () => ownedBy(session.id);

const TYPING = 400;
/** 한 번에 보내는 연산 */
const MAX_OPS = 200;
const MAX_BYTES = 900_000;
const MAX_TITLE = 200;
const RETRIES = [1000, 2000, 4000, 8000, 15000];
/** 이 안에 이어 쓴 글자는 한 번에 되돌린다 */
const TYPING_GROUP = 1000;
const HISTORY = 200;
const MAX_MERGES = 5;

export interface Caret {
  id: string;
  at: number;
  /** 표 블럭의 칸 */
  cell?: { row: string; col: string };
}

export interface Span {
  from: number;
  to: number;
}

/** 고친 뒤 커서를 둘 자리. title 은 제목이다 */
export type Target = Caret | 'title' | null;

export type Tables = Readonly<Record<string, Table>>;

interface Step {
  blocks: Block[];
  tables: Tables;
  caret: Caret | null;
}

interface Head {
  title: string;
  icon: string | null;
}

interface Saved {
  rev: string;
  head: string;
  revs: Record<string, string>;
  /** 저장하기 전과 뒤의 표 */
  tables: Record<string, { was: string | null; rev: string }>;
}

type AnyOp = Op | TableOp | Record<string, unknown>;

const tableOps = (ops: readonly AnyOp[]): TableOp[] => ops.filter((o): o is TableOp => 'table' in o);

/** 한 번에 보낼 만큼 */
function batch(ops: readonly AnyOp[]): AnyOp[] {
  const out: AnyOp[] = [];
  let bytes = 0;
  for (const o of ops.slice(0, MAX_OPS)) {
    bytes += new TextEncoder().encode(JSON.stringify(o)).length;
    if (out.length > 0 && bytes > MAX_BYTES) break;
    out.push(o);
  }
  return out;
}

const readable = (page: Page): Record<string, Table> => Object.fromEntries(Object.entries(page.tables).filter((e): e is [string, Table] => e[1] !== null));

/** saving 은 보내는 중, failed 는 다시 보낼 것, rejected 는 서버가 받지 않은 것, gone 은 지워진 페이지 */
export type SaveState = 'idle' | 'saving' | 'failed' | 'rejected' | 'gone';

const NO_TABLE: Table = { rev: '', cols: [], rows: [] };

interface PulledTables {
  saved: Tables;
  mine: Tables;
  clashes: ReadonlyMap<string, Clashes>;
  changed: Set<string>;
  late: { at: CellAt; noRow: boolean; noCol: boolean } | null;
  owed: boolean;
  lost: boolean;
}

/** 바뀐 것이 없으면 같은 것을 준다 */
function mapTables(tables: Tables, change: (t: Table, id: string) => Table): Tables {
  let touched = false;
  const out = Object.fromEntries(
    Object.entries(tables).map(([id, t]) => {
      const next = change(t, id);
      touched ||= next !== t;
      return [id, next];
    }),
  );
  return touched ? out : tables;
}

/** 이것 다음으로 옮긴 목록. 바뀌지 않으면 undefined */
function placed<T extends { id: string }>(list: readonly T[], id: string, after: string | null): T[] | undefined {
  const item = list.find((x) => x.id === id);
  if (!item || after === id || (after !== null && !list.some((x) => x.id === after))) return undefined;
  const rest = list.filter((x) => x.id !== id);
  const i = after === null ? 0 : rest.findIndex((x) => x.id === after) + 1;
  const out = [...rest.slice(0, i), item, ...rest.slice(i)];
  return out.some((x, n) => x !== list[n]) ? out : undefined;
}

/** 페이지 하나의 편집. 화면의 글과 저장된 글을 견줘 다른 것만 보낸다 */
export class Editor {
  readonly id: string;
  /** 이름들과 표 같은 블럭 밖의 것 */
  page = $state.raw<Page>(undefined as unknown as Page);
  title = $state('');
  icon = $state<string | null>(null);
  blocks = $state.raw<Block[]>([]);
  conflicts = $state.raw<ReadonlyMap<string, Conflict>>(new Map());
  tables = $state.raw<Tables>({});
  /** 표마다 다른 곳과 어긋난 것 */
  clashes = $state.raw<ReadonlyMap<string, Clashes>>(new Map());
  /** 제목을 다른 곳에서 다르게 바꿨으면 저장된 제목 */
  titleConflict = $state<string | null>(null);
  state = $state<SaveState>('idle');
  /** 마지막으로 글을 쓰던 자리 */
  caret: Caret | null = null;
  /** 지금 커서를 두고 쓰는 블럭 */
  writing: string | null = null;
  /** 지금 고치는 칸 */
  writingCell: CellAt | null = null;
  /** 떠날 때 커밋할 것이 있는지 */
  touched = false;
  /** 다른 곳의 변경을 넣기 전에 부르고, 돌려준 것을 넣은 뒤에 부른다 */
  around: (() => () => void) | null = null;
  /** 바깥에서 커서를 옮길 때. 편집 화면이 있으면 그것이 맡는다 */
  goto: ((to: Target) => void) | null = null;

  #saved: Block[] = [];
  #savedTables: Tables = {};
  #head: Head & { rev: string } = { title: '', icon: null, rev: '' };
  /** 마지막으로 본 페이지 전체의 해시 */
  #rev = '';
  #sentTitle: string | null = null;
  /** 조합 중인 블럭. 제목이면 title */
  #held: string | null = null;
  #heldCell: CellAt | null = null;
  /** 조합이 끝나면 받을 변경이 있는 블럭. 제목이면 title */
  #late: string | null = null;
  #lateGone = false;
  /** 조합이 끝나면 받을 변경이 있는 칸 */
  #lateCell: { at: CellAt; noRow: boolean; noCol: boolean } | null = null;
  /** 조합이 끝나면 다시 읽을지 */
  #owed = false;
  /** 저장한 뒤에 다시 읽을지 */
  #stale = false;
  #births = new Map<string, Head>();
  /** 조합이 끝나면 놓을 파일 */
  #arrived = new Map<string, StoredFile>();
  /** 저장됐는지 모른 채 보낸 블럭의 내용 */
  #sent = new Map<string, Set<string>>();
  #sentCells = new Map<string, Map<string, Set<string>>>();
  #undo: Step[] = [];
  #redo: Step[] = [];
  #group = { id: '', at: 0 };
  /** 미뤄 둔 저장 */
  #timer: ReturnType<typeof setTimeout> | undefined;
  #tries = 0;
  #queue: Promise<unknown> = Promise.resolve();
  #closed = false;
  #onnames: () => void;
  #onlost: () => void;
  #onlanded: () => void;

  /** onlost 는 다시 읽으니 페이지가 없을 때, onlanded 는 올리던 것을 모두 놓았을 때 */
  constructor(page: Page, onnames: () => void, onlost: () => void, onlanded: () => void) {
    this.id = page.id;
    this.#onnames = onnames;
    this.#onlost = onlost;
    this.#onlanded = onlanded;
    this.#adopt(page);
    this.title = page.title;
    this.icon = page.icon;
    this.blocks = page.blocks ?? [];
    this.tables = this.#savedTables;
  }

  #adopt(page: Page): void {
    this.page = page;
    this.#rev = page.rev;
    this.#saved = page.blocks ?? [];
    this.#savedTables = readable(page);
    this.#head = { title: page.title, icon: page.icon, rev: page.head ?? '' };
  }

  // 편집

  get(id: string): Block | undefined {
    return this.blocks.find((b) => b.id === id);
  }

  #written(id: string): Written | undefined {
    const b = this.get(id);
    return isWritten(b) && !this.conflicts.has(id) ? b : undefined;
  }

  #at(id: string): number {
    return this.blocks.findIndex((b) => b.id === id);
  }

  /** 글 조각을 글자로. 코드에 넣을 때 쓴다 */
  #asText = (c: readonly Piece[]): string => plain(c, this.page);

  /** 이 종류에 넣을 수 있는 글. 코드는 글자만이다 */
  #fit(t: Block['t'], c: readonly Piece[]): Piece[] {
    if (t === 'code') return codeOf(c, this.#asText);
    return allowsBreaks(t) ? [...c] : oneLine(c);
  }

  #commit(blocks: Block[], typing = '', tables: Tables = this.tables): void {
    const now = Date.now();
    const joined = typing !== '' && this.#group.id === typing && now - this.#group.at < TYPING_GROUP;
    if (!joined) {
      this.#undo.push({ blocks: this.blocks, tables: this.tables, caret: this.caret });
      if (this.#undo.length > HISTORY) this.#undo.shift();
    }
    this.#redo = [];
    this.#group = { id: typing, at: now };
    this.#put(blocks, tables);
    this.#changed(typing === '' ? 0 : TYPING);
  }

  #put(blocks: Block[], tables: Tables = this.tables): void {
    // 일시 열이 없는 표는 표로 보인다
    this.blocks = blocks.map((b) => {
      const t = b.t === 'table' && b.view === 'calendar' ? own(tables, b.table) : undefined;
      return t && !t.cols.some((c) => c.t === 'datetime') ? ({ ...b, view: 'table' } as Block) : b;
    });
    this.tables = tables;
    uploads.follow(this, new Set([...blocks.flatMap(upsOf), ...Object.values(tables).flatMap(upsIn)]));
  }

  #replace(id: string, ...put: Block[]): Block[] {
    return this.blocks.flatMap((b) => (b.id === id ? put : [b]));
  }

  /** 되돌릴 모양을 모두 고친다 */
  #past(change: (blocks: Block[]) => Block[]): void {
    this.#pastSteps((s) => ({ ...s, blocks: change(s.blocks) }));
  }

  #pastTables(change: (t: Table, id: string) => Table): void {
    this.#pastSteps((s) => ({ ...s, tables: mapTables(s.tables, change) }));
  }

  #pastSteps(each: (s: Step) => Step): void {
    this.#undo = this.#undo.map(each);
    this.#redo = this.#redo.map(each);
  }

  #forget(): void {
    this.#undo = [];
    this.#redo = [];
    this.#group = { id: '', at: 0 };
  }

  write(id: string, c: Piece[]): void {
    const b = this.#written(id);
    if (!b) return;
    this.writing = id;
    this.#commit(this.#replace(id, { ...b, c: b.t === 'code' ? codeOf(c, this.#asText) : tidy(c) } as Block), id);
  }

  toggle(id: string): void {
    const b = this.#written(id);
    if (b?.t === 'check') this.#commit(this.#replace(id, { ...b, on: !b.on }));
  }

  convert(id: string, shape: Shape): void {
    this.convertAll([id], shape);
  }

  /** 여러 블럭의 종류를 한 번에 바꾼다. 올리는 중인 파일이 든 글은 코드가 되지 않는다 */
  convertAll(ids: readonly string[], shape: Shape): void {
    const turn = (b: Block): Block => {
      const w = this.#written(b.id);
      if (!w || !ids.includes(b.id) || (shape.t === 'code' && upsOf(w).length > 0)) return b;
      return reshape(w, shape, this.#asText);
    };
    const next = this.blocks.map(turn);
    if (next.some((b, i) => b !== this.blocks[i] && keyOf(b) !== keyOf(this.blocks[i] as Block))) this.#commit(next);
  }

  /** 자동 변환. 앞에 쓴 표시를 지우고 종류를 바꾼다 */
  convertFrom(id: string, mark: number, shape: Shape): Target {
    const b = this.#written(id);
    if (!b || (shape.t === 'code' && upsOf(b).length > 0)) return null;
    this.#commit(this.#replace(id, reshape({ ...b, c: slice(b.c, mark) } as Written, shape, this.#asText)));
    return { id, at: 0 };
  }

  /** 코드의 언어. undefined 면 언어가 없다 */
  setLang(id: string, lang: string | undefined): void {
    const b = this.#written(id);
    if (b?.t !== 'code' || b.lang === lang) return;
    const { lang: _, ...rest } = b;
    this.#commit(this.#replace(id, lang === undefined ? rest : { ...rest, lang }));
  }

  /** 코드의 엔터는 줄바꿈이다. 비어 있는 마지막 줄에서는 그 줄을 지우고 아래에 텍스트 블럭을 만든다 */
  codeEnter(id: string, at: Span): Target {
    const b = this.#written(id);
    if (b?.t !== 'code') return null;
    const text = textOf(b.c);
    if (at.from === at.to && at.to === text.length && text.endsWith('\n')) {
      const next = blank({ t: 'text' }, [], depthsOf(this.blocks)[this.#at(id)] ?? 0);
      this.#commit(this.#replace(id, { ...b, c: codeOf([text.slice(0, -1)]) }, next));
      return { id: next.id, at: 0 };
    }
    this.#commit(this.#replace(id, { ...b, c: codeOf(splice(b.c, at.from, at.to, ['\n'])) }));
    return { id, at: at.from + 1 };
  }

  /** 코드 바로 아래에 텍스트 블럭을 만든다 */
  codeLeave(id: string): Target {
    const i = this.#at(id);
    return this.insert(id, blank({ t: 'text' }, [], depthsOf(this.blocks)[i] ?? 0));
  }

  /**
   * open 은 펼친 토글인지. 펼친 토글의 다음은 안쪽 맨 앞, 접힌 토글의 다음은 안쪽의 뒤다.
   * 안쪽이 있는 블럭의 끝에서는 안쪽 맨 앞에 첫 안쪽 블럭과 같은 종류로 넣는다. 들여 쓴 빈 항목도 같은 단계의 다음 항목을 만든다
   */
  enter(id: string, at: Span, open = false): Target {
    const b = this.#written(id);
    if (!b) return null;
    if (b.t === 'code') return this.codeEnter(id, at);
    const depths = depthsOf(this.blocks);
    const i = this.#at(id);
    const depth = depths[i] ?? 0;
    if (isEmpty(b) && depth === 0 && (b.t === 'check' || b.t === 'bullet' || b.t === 'number' || b.t === 'toggle')) {
      this.convert(id, { t: 'text' });
      return { id, at: 0 };
    }
    const left = slice(b.c, 0, at.from);
    const right = slice(b.c, at.to);
    if (at.from === 0 && right.length > 0) {
      // 맨 앞에서는 위에 빈 블럭을 넣는다
      const up = blank(nextShape(b), [], depth);
      this.#commit(this.#replace(id, up, { ...b, c: right } as Block));
      return { id, at: 0 };
    }
    if (b.t === 'toggle') {
      const next = open ? blank({ t: 'text' }, right, depth + 1) : blank({ t: 'toggle' }, right, depth);
      const end = open ? i + 1 : endOf(depths, i);
      const list = this.blocks.map((x) => (x.id === id ? ({ ...b, c: left } as Block) : x));
      this.#commit([...list.slice(0, end), next, ...list.slice(end)]);
      return { id: next.id, at: 0 };
    }
    const inner = this.blocks[i + 1];
    const inside = inner !== undefined && (depths[i + 1] ?? 0) > depth;
    const shape = inside ? (isWritten(inner) ? nextShape(inner) : { t: 'text' as const }) : nextShape(b);
    const next = blank(shape, right, inside ? depth + 1 : depth);
    this.#commit(this.#replace(id, { ...b, c: left } as Block, next));
    return { id: next.id, at: 0 };
  }

  /**
   * 들여쓰기와 내어쓰기. 블럭마다 안쪽도 함께 옮기고, 바로 앞 블럭보다 깊어질 수 없다.
   * 바뀐 것이 있으면 true
   */
  indent(ids: readonly string[], by: -1 | 1): boolean {
    let list = [...this.blocks];
    const done = new Set<string>();
    let changed = false;
    for (const id of list.map((b) => b.id).filter((x) => ids.includes(x))) {
      if (done.has(id) || this.conflicts.has(id)) continue;
      const depths = depthsOf(list);
      const i = list.findIndex((b) => b.id === id);
      const end = endOf(depths, i);
      for (let j = i; j < end; j++) done.add((list[j] as Block).id);
      const d = depths[i] ?? 0;
      const deepest = Math.max(...depths.slice(i, end));
      if (by > 0 && (i === 0 || (depths[i - 1] ?? 0) < d || deepest >= MAX_INDENT)) continue;
      if (by < 0 && d === 0) continue;
      list = list.map((b, j) => (j >= i && j < end ? withIndent(b, (depths[j] ?? 0) + by) : b));
      changed = true;
    }
    if (changed) this.#commit(list);
    return changed;
  }

  /** 앞에서 지우기. 커서를 글 칸이 아닌 블럭에 두어야 하면 그 블럭을 준다. hidden 은 접혀 보이지 않는 블럭 */
  back(id: string, hidden: ReadonlySet<string> = new Set()): Target {
    const b = this.#written(id);
    if (!b) return null;
    if (b.t === 'code' && !isEmpty(b)) return { id, at: 0 };
    if (b.t !== 'text') {
      this.convert(id, { t: 'text' });
      return { id, at: 0 };
    }
    const i = this.#at(id);
    if ((depthsOf(this.blocks)[i] ?? 0) > 0) {
      this.indent([id], -1);
      return { id, at: 0 };
    }
    const prev = this.blocks.slice(0, i).findLast((x) => !hidden.has(x.id));
    if (!prev) {
      if (isEmpty(b) && this.blocks.length > 1) this.#commit(this.#replace(id));
      return 'title';
    }
    if (!this.#written(prev.id) || !isWritten(prev)) {
      if (isEmpty(b)) this.#commit(this.#replace(id));
      return { id: prev.id, at: -1 };
    }
    return this.#join(prev, b);
  }

  /** 끝에서 지우기. 다음 블럭을 이어 붙인다 */
  forward(id: string, hidden: ReadonlySet<string> = new Set()): Target {
    const b = this.#written(id);
    const next = this.blocks.slice(this.#at(id) + 1).find((x) => !hidden.has(x.id));
    if (!b || !next || this.conflicts.has(next.id) || b.t === 'code') return null;
    if (!isWritten(next) || !this.#written(next.id)) return { id: next.id, at: 0 };
    return this.#join(b, next);
  }

  #join(a: Written, b: Written): Target {
    const at = lengthOf(a.c);
    if (a.t === 'code' && upsOf(b).length > 0) return { id: b.id, at: 0 };
    const c = a.t === 'code' ? codeOf([...a.c, ...this.#fit('code', b.c)]) : tidy([...a.c, ...this.#fit(a.t, b.c)]);
    this.#commit(this.blocks.flatMap((x) => (x.id === a.id ? [{ ...a, c } as Block] : x.id === b.id ? [] : [x])));
    return { id: a.id, at };
  }

  /** 여러 줄은 줄마다 블럭이 된다 */
  paste(id: string, text: string, at: Span): Target {
    const b = this.#written(id);
    if (!b) return null;
    const lines = clean(text).replace(/\n+$/, '').split('\n');
    const left = slice(b.c, 0, at.from);
    const right = slice(b.c, at.to);
    const first = withIcons(lines[0] ?? '');
    if (lines.length === 1) {
      this.#commit(this.#replace(id, { ...b, c: tidy([...left, ...first, ...right]) } as Block));
      return { id, at: at.from + lengthOf(first) };
    }
    const depth = depthsOf(this.blocks)[this.#at(id)] ?? 0;
    const made = lines.slice(1).map((line) => blank(nextShape(b), withIcons(line), depth));
    const last = made.at(-1) as Written;
    const end = lengthOf(last.c);
    last.c = tidy([...last.c, ...right]);
    this.#commit(this.#replace(id, { ...b, c: tidy([...left, ...first]) } as Block, ...made));
    return { id: last.id, at: end };
  }

  /** 코드가 든 글을 붙여 넣는다. 커서 앞의 글은 이 블럭에 남고 뒤의 글은 마지막 블럭 다음에 온다 */
  pasteParts(id: string, parts: readonly Part[], at: Span): Target {
    const b = this.#written(id);
    if (!b) return null;
    const depth = depthsOf(this.blocks)[this.#at(id)] ?? 0;
    const made: Block[] = parts.flatMap((p): Block[] => {
      if ('code' in p) return [blank({ t: 'code', ...(p.lang !== undefined && { lang: p.lang }) }, codeOf([clean(p.code)]), depth)];
      return clean(p.text)
        .split('\n')
        .map((line) => blank(nextShape(b), withIcons(line), depth));
    });
    const left = slice(b.c, 0, at.from);
    const right = slice(b.c, at.to);
    const keep = lengthOf(left) > 0 ? [{ ...b, c: tidy(left) } as Block] : [];
    const tail = lengthOf(right) > 0 ? [blank(nextShape(b), right, depth)] : [];
    this.#commit(this.#replace(id, ...keep, ...made, ...tail));
    const last = made.at(-1);
    return last ? { id: last.id, at: -1 } : null;
  }

  /** 이 블럭 다음에 넣는다. null 이면 맨 앞 */
  insert(after: string | null, block: Block): Target {
    const i = after === null ? 0 : this.#at(after) + 1;
    this.#commit([...this.blocks.slice(0, i), block, ...this.blocks.slice(i)]);
    return { id: block.id, at: 0 };
  }

  /** 글을 쓸 빈 블럭. 그 자리에 이미 있으면 그것을 쓴다 */
  blankAfter(after: string | null): Target {
    const next = this.blocks[after === null ? 0 : this.#at(after) + 1];
    if (next && this.#written(next.id)?.t === 'text' && isBlank(next)) return { id: next.id, at: 0 };
    return this.insert(after, blank());
  }

  /** 아무것도 쓰지 않은 텍스트 블럭을 지운다. 만들었다가 지운 것이라 되돌리기에 남기지 않는다 */
  dropBlank(id: string): void {
    const b = this.#written(id);
    if (b?.t !== 'text' || !isBlank(b)) return;
    this.#put(this.blocks.filter((x) => x.id !== id));
    this.#changed(0);
  }

  /** 이어진 블럭을 이웃 블럭(과 그 안쪽)의 반대편으로 옮긴다. ids 는 안쪽까지 든 것이다 */
  step(ids: readonly string[], by: -1 | 1): void {
    const depths = depthsOf(this.blocks);
    const first = this.#at(ids[0] ?? '');
    const last = this.#at(ids.at(-1) ?? '');
    if (first < 0 || last < 0) return;
    const d = depths[first] ?? 0;
    if (by > 0) {
      const next = last + 1;
      if (!this.blocks[next]) return;
      this.place(ids, (this.blocks[endOf(depths, next) - 1] as Block).id);
      return;
    }
    let prev = first - 1;
    if (prev < 0) return;
    while (prev > 0 && (depths[prev] ?? 0) > d) prev -= 1;
    this.place(ids, this.blocks[prev - 1]?.id ?? null);
  }

  /** 이 블럭 다음으로 옮긴다. null 이면 맨 앞. 옮긴 것은 놓인 자리의 다음 블럭과 같은 단계가 된다 */
  place(ids: readonly string[], after: string | null): void {
    if (after !== null && (ids.includes(after) || !this.get(after))) return;
    const depths = new Map(depthsOf(this.blocks).map((d, i) => [(this.blocks[i] as Block).id, d]));
    const moved = this.blocks.filter((b) => ids.includes(b.id));
    const rest = this.blocks.filter((b) => !ids.includes(b.id));
    const i = after === null ? 0 : rest.findIndex((x) => x.id === after) + 1;
    const near = rest[i];
    const prev = rest[i - 1];
    const top = depths.get(moved[0]?.id ?? '') ?? 0;
    const room = prev ? (depths.get(prev.id) ?? 0) + 1 : 0;
    const to = near ? Math.min(depths.get(near.id) ?? 0, room) : Math.min(top, room);
    const shifted = moved.map((b) => withIndent(b, Math.max(0, (depths.get(b.id) ?? 0) + to - top)));
    const next = [...rest.slice(0, i), ...shifted, ...rest.slice(i)];
    if (next.some((x, n) => keyOf(x) !== keyOf(this.blocks[n] as Block) || x.id !== this.blocks[n]?.id)) this.#commit(next);
  }

  /** 하위 페이지와 표는 지우지 않는다 */
  remove(ids: readonly string[]): Target {
    const gone = this.blocks.filter((b) => ids.includes(b.id));
    if (gone.length === 0 || gone.some(ownsDocument)) return null;
    const near = this.#near(ids);
    this.conflicts = new Map([...this.conflicts].filter(([k]) => !ids.includes(k)));
    this.#commit(this.blocks.filter((b) => !ids.includes(b.id)));
    return near;
  }

  /** 지운 뒤에 설 자리 */
  #near(ids: readonly string[]): Target {
    const i = this.blocks.findIndex((b) => ids.includes(b.id));
    const near = this.blocks[i - 1] ?? this.blocks.slice(i).find((b) => !ids.includes(b.id));
    return near ? { id: near.id, at: -1 } : 'title';
  }

  /** 블럭째 붙여 넣는다. 비었으면 그 자리에, 아니면 다음에 */
  pasteBlocks(id: string, blocks: readonly Block[], names: Pick<Page, 'pages' | 'files' | 'users'>): Target {
    const b = this.#written(id);
    if (!b) return null;
    const join = <T>(a: Record<string, T>, c: Record<string, T>): Record<string, T> => ({ ...a, ...c });
    this.page = {
      ...this.page,
      pages: join(names.pages, this.page.pages),
      files: join(names.files, this.page.files),
      users: join(names.users, this.page.users),
    };
    // 붙여 넣은 것은 이 블럭의 단계에서 시작한다
    const depth = depthsOf(this.blocks)[this.#at(id)] ?? 0;
    const inner = depthsOf(blocks);
    const put = blocks.map((x, i) => withIndent(x, (inner[i] ?? 0) + depth));
    this.#commit(this.#replace(id, ...(isBlank(b) ? [] : [b]), ...put));
    const last = put.at(-1);
    return last ? { id: last.id, at: -1 } : null;
  }

  /** 글이 있으면 다음에, 비었으면 그 자리에 하위 페이지를 만든다 */
  addChild(id: string, name: PageName): void {
    const b = this.get(id);
    const child: Block = { id: newId('b'), rev: '', t: 'page', page: name.id };
    this.#births.set(name.id, { title: name.title, icon: name.icon });
    this.know(name);
    const swap = isBlank(b);
    this.#commit(this.#replace(id, ...(b && !swap ? [b, child] : [child])));
    this.#forget();
  }

  /** 맨 끝에 하위 페이지를 만든다 */
  appendChild(name: PageName): { id: string; at: number } {
    const child: Block = { id: newId('b'), rev: '', t: 'page', page: name.id };
    this.#births.set(name.id, { title: name.title, icon: name.icon });
    this.know(name);
    this.#commit([...this.blocks, child]);
    this.#forget();
    return { id: child.id, at: 0 };
  }

  /** 비었으면 페이지 참조 블럭이 되고, 글이 있으면 글 사이에 넣는다 */
  addRef(id: string, at: number, name: PageName): Target {
    const b = this.#written(id);
    if (!b) return null;
    this.know(name);
    if (isBlank(b)) {
      const ref: Block = { id: b.id, rev: b.rev, t: 'pageref', page: name.id };
      const next = this.blocks[this.#at(id) + 1];
      const tail = next && isWritten(next) ? [] : [blank()];
      this.#commit(this.#replace(id, ref, ...tail));
      return { id: next && tail.length === 0 ? next.id : (tail[0] as Block).id, at: 0 };
    }
    const c = tidy([...slice(b.c, 0, at), { page: name.id }, ...slice(b.c, at)]);
    this.#commit(this.#replace(id, { ...b, c } as Block));
    return { id, at: at + 1 };
  }

  // 리마인더와 멘션

  /** 비었으면 리마인더 블럭이 되고, 글이 있으면 글 사이에 넣는다 */
  addRemind(id: string, at: number, when: string): Target {
    const b = this.#written(id);
    if (!b) return null;
    if (isBlank(b)) {
      this.convert(id, { t: 'remind', at: when, ...mine() });
      return { id, at: 0 };
    }
    this.#commit(this.#replace(id, { ...b, c: splice(b.c, at, at, [{ remind: when, ...mine() }]) } as Block));
    return { id, at: at + 1 };
  }

  /** 리마인더 블럭의 때. null 이면 글만 남긴다 */
  setRemind(id: string, when: string | null): Target {
    const b = this.#written(id);
    if (b?.t !== 'remind') return null;
    if (b.at !== when) this.convert(id, when === null ? { t: 'text' } : { t: 'remind', at: when, ...mine() });
    return { id, at: -1 };
  }

  /** 글 사이의 리마인더. null 이면 뺀다 */
  setRemindAt(id: string, at: number, when: string | null): Target {
    const b = this.#written(id);
    if (!b) return null;
    const next = swapRemind(b.c, at, when, mine());
    if (next) this.#commit(this.#replace(id, { ...b, c: next } as Block));
    return { id, at: when === null ? at : at + 1 };
  }

  knowUser(id: number, name: string): void {
    this.page = { ...this.page, users: { ...this.page.users, [id]: name } };
  }

  // 파일

  /** 이 블럭 다음에 올린다. null 이면 맨 앞. 빈 글 블럭이면 그 자리에 놓는다 */
  attach(after: string | null, files: readonly File[], swap = true): Target {
    const made = files.map((f): Block => ({ id: newId('b'), rev: '', t: 'upload', up: uploads.make(this, f).id }));
    return this.#drop(after, made, swap);
  }

  /** 글 사이에 올린다 */
  attachText(id: string, at: number, files: readonly File[]): Target {
    const b = this.#written(id);
    if (!b) return this.attach(this.get(id) ? id : (this.blocks.at(-1)?.id ?? null), files);
    const put = files.map((f): Piece => ({ up: uploads.make(this, f).id }));
    this.#commit(this.#replace(id, { ...b, c: splice(b.c, at, at, put) } as Block));
    return { id, at: at + put.length };
  }

  /** 이미 올린 파일. 비었으면 파일 블럭이 되고, 글이 있으면 글 사이에 넣는다 */
  addFile(id: string, at: number, file: StoredFile): Target {
    const b = this.#written(id);
    if (!b) return null;
    this.#knowFile(file);
    if (isBlank(b)) return this.#drop(id, [fileBlock(newId('b'), file.id, file)], true);
    this.#commit(this.#replace(id, { ...b, c: splice(b.c, at, at, [{ file: file.id }]) } as Block));
    return { id, at: at + 1 };
  }

  #drop(after: string | null, made: readonly Block[], swap: boolean): Target {
    const i = after === null ? -1 : this.#at(after);
    const b = this.blocks[i];
    if (!swap || !b || !isBlank(b) || this.conflicts.has(b.id)) {
      this.#commit([...this.blocks.slice(0, i + 1), ...made, ...this.blocks.slice(i + 1)]);
      const last = made.at(-1);
      return last ? { id: last.id, at: 0 } : null;
    }
    // 이어서 쓸 자리를 남긴다
    const next = this.blocks[i + 1];
    const tail = next && isBlank(next) && !this.conflicts.has(next.id) ? [] : [blank()];
    this.#commit(this.#replace(b.id, ...made, ...tail));
    return { id: (tail[0] ?? (next as Block)).id, at: 0 };
  }

  #knowFile({ id, ...meta }: StoredFile): void {
    this.page = { ...this.page, files: { ...this.page.files, [id]: meta } };
  }

  #file(id: string): FileBlock | undefined {
    const b = this.get(id);
    return b?.t === 'file' ? b : undefined;
  }

  showAs(id: string, as: FileBlock['as']): void {
    const b = this.#file(id);
    if (!b || b.as === as) return;
    const { w: _, ...rest } = b;
    const meta = this.page.files[b.file];
    const w = as === 'thumb' && meta ? thumbWidth(meta) : undefined;
    this.#commit(this.#replace(id, w === undefined ? { ...rest, as } : { ...rest, as, w }));
  }

  resize(id: string, width: number): void {
    const b = this.#file(id);
    const w = Math.min(MAX_THUMB, Math.max(MIN_THUMB, Math.round(width)));
    if (b?.as === 'thumb' && b.w !== w) this.#commit(this.#replace(id, { ...b, w }));
  }

  // 표

  #table(id: string): Table | undefined {
    return own(this.tables, id);
  }

  #edit(id: string, next: Table, typing = ''): void {
    if (next !== this.#table(id)) this.#commit(this.blocks, typing, { ...this.tables, [id]: next });
  }

  /** 아직 고르지 않은 칸은 고칠 수 없다 */
  clashed(at: CellAt): boolean {
    const open = this.clashes.get(at.table);
    if (!open) return false;
    return open.has(`cell ${at.row} ${at.col}`) || open.has(`row ${at.row}`) || open.has(`col ${at.col}`);
  }

  /** typing 은 이어 쓰는 글이라 한 번에 되돌린다 */
  setCell(at: CellAt, v: CellValue | undefined, typing = false): void {
    const t = this.#table(at.table);
    const row = t?.rows.find((r) => r.id === at.row);
    const col = t?.cols.find((c) => c.id === at.col);
    if (!t || !row || !col || !fits(col, v) || this.clashed(at)) return;
    const old = own(row, at.col);
    const next = Array.isArray(v) ? tidy(v) : v;
    if (cellKey(old) === cellKey(next) && cellUps(old).join() === cellUps(next).join()) return;
    if (typing) this.writingCell = at;
    this.#edit(at.table, setCell(t, at.row, at.col, next), typing ? `${at.table} ${at.row} ${at.col}` : '');
  }

  /** 이 행 다음에 넣는다. null 이면 맨 앞 */
  addRow(table: string, after: string | null, cells: Omit<Row, 'id'> = {}): string | null {
    const t = this.#table(table);
    if (!t) return null;
    const row = { id: newId('r'), ...cells } as Row;
    const i = after === null ? 0 : t.rows.findIndex((r) => r.id === after) + 1;
    this.#edit(table, { ...t, rows: [...t.rows.slice(0, i), row, ...t.rows.slice(i)] });
    return row.id;
  }

  removeRow(table: string, id: string): void {
    const t = this.#table(table);
    if (!t) return;
    this.#unclash(table, (c) => (c.what === 'row' || c.what === 'cell') && c.row === id);
    this.#edit(table, { ...t, rows: t.rows.filter((r) => r.id !== id) });
  }

  /** 이 행 다음으로 옮긴다. null 이면 맨 앞 */
  placeRow(table: string, id: string, after: string | null): void {
    const t = this.#table(table);
    const rows = t && placed(t.rows, id, after);
    if (t && rows) this.#edit(table, { ...t, rows });
  }

  addCol(table: string, after: string | null, type: ColumnType): string | null {
    const t = this.#table(table);
    if (!t) return null;
    const col: Column = { id: newId('c'), t: type, name: autoName(type, t.cols.map((c) => c.name)) };
    if (type === 'kind') col.kinds = [];
    const i = after === null ? 0 : t.cols.findIndex((c) => c.id === after) + 1;
    this.#edit(table, { ...t, cols: [...t.cols.slice(0, i), col, ...t.cols.slice(i)] });
    return col.id;
  }

  /** 마지막 열은 지우지 않는다 */
  removeCol(table: string, id: string): void {
    const t = this.#table(table);
    if (!t || t.cols.length < 2) return;
    this.#unclash(table, (c) => c.what !== 'row' && c.col === id);
    this.#edit(table, { ...t, cols: t.cols.filter((c) => c.id !== id), rows: t.rows.map((r) => withCell(r, id, undefined)) });
  }

  placeCol(table: string, id: string, after: string | null): void {
    const t = this.#table(table);
    const cols = t && placed(t.cols, id, after);
    if (t && cols) this.#edit(table, { ...t, cols });
  }

  /** 자동 이름과 같으면 별칭을 지운다 */
  renameCol(table: string, id: string, alias: string): void {
    const t = this.#table(table);
    const col = t?.cols.find((c) => c.id === id);
    if (!t || !col) return;
    const { alias: _, ...rest } = col;
    const name = clean(alias).replace(/\s+/g, ' ').trim();
    const next: Column = name === '' || name === col.name ? rest : { ...rest, alias: name };
    if (next.alias !== col.alias) this.#edit(table, { ...t, cols: t.cols.map((c) => (c.id === id ? next : c)) });
  }

  /** 목록에서 빠진 구분을 쓰던 칸은 비운다 */
  setKinds(table: string, id: string, kinds: Kind[]): void {
    const t = this.#table(table);
    const col = t?.cols.find((c) => c.id === id);
    if (!t || !col) return;
    const next = { ...col, kinds };
    this.#unclash(table, (c) => c.what === 'kind' && c.col === id && !kinds.some((k) => k.id === c.kind));
    const rows = t.rows.map((r) => (fits(next, own(r, id)) ? r : withCell(r, id, undefined)));
    this.#edit(table, { ...t, cols: t.cols.map((c) => (c.id === id ? next : c)), rows });
  }

  /** 새 구분을 만들어 그 칸에 넣는다 */
  addKind(at: CellAt, kind: Kind): void {
    const t = this.#table(at.table);
    const col = t?.cols.find((c) => c.id === at.col);
    if (!t || !col || this.clashed(at)) return;
    const cols = t.cols.map((c) => (c.id === at.col ? { ...c, kinds: [...(c.kinds ?? []), kind] } : c));
    this.#edit(at.table, setCell({ ...t, cols }, at.row, at.col, kind.id));
  }

  setView(id: string, view: TableBlock['view']): void {
    const b = this.get(id);
    if (b?.t === 'table' && b.view !== view) this.#commit(this.#replace(id, { ...b, view }));
  }

  /** 내용 칸에 조각을 넣고 그 뒤의 자리를 준다 */
  #insertCell(cell: CellAt, at: number, put: readonly Piece[]): number {
    const t = this.#table(cell.table);
    if (!t || this.clashed(cell)) return at;
    const c = piecesOf(cellOf(t, cell.row, cell.col));
    const to = Math.min(at, lengthOf(c));
    this.#edit(cell.table, setCell(t, cell.row, cell.col, splice(c, to, to, put)));
    return to + put.length;
  }

  attachCell(cell: CellAt, at: number, files: readonly File[]): number {
    if (this.clashed(cell)) return at;
    return this.#insertCell(cell, at, files.map((f): Piece => ({ up: uploads.make(this, f).id })));
  }

  addCellFile(cell: CellAt, at: number, file: StoredFile): number {
    this.#knowFile(file);
    return this.#insertCell(cell, at, [{ file: file.id }]);
  }

  addCellRef(cell: CellAt, at: number, name: PageName): number {
    this.know(name);
    return this.#insertCell(cell, at, [{ page: name.id }]);
  }

  /** 칸이 가진 새 페이지를 만든다 */
  addCellChild(cell: CellAt, at: number, name: PageName): number {
    this.#births.set(name.id, { title: name.title, icon: name.icon });
    this.know(name);
    return this.#insertCell(cell, at, [{ child: name.id }]);
  }

  /** 칸의 페이지 이름을 함께 보낸다. 서버에 없는 페이지(새로 만든 것, 되돌려 다시 넣은 것)는 이 이름으로 만든다 */
  #withPages(o: TableOp): TableOp {
    const ids = opChildren(o);
    if (ids.length === 0) return o;
    const pages: Record<string, Head> = {};
    for (const id of ids) {
      const n = this.#births.get(id) ?? own(this.page.pages, id);
      pages[id] = { title: n?.title ?? '', icon: n?.icon ?? null };
    }
    return { ...o, pages };
  }

  addCellRemind(cell: CellAt, at: number, when: string): number {
    return this.#insertCell(cell, at, [{ remind: when, ...mine() }]);
  }

  /** 칸의 글 사이의 리마인더. null 이면 뺀다 */
  setCellRemind(cell: CellAt, at: number, when: string | null): number {
    const t = this.#table(cell.table);
    if (!t || this.clashed(cell)) return at;
    const next = swapRemind(piecesOf(cellOf(t, cell.row, cell.col)), at, when, mine());
    if (next) this.#edit(cell.table, setCell(t, cell.row, cell.col, next));
    return when === null ? at : at + 1;
  }

  #unclash(table: string, done: (c: Clash) => boolean): void {
    const open = this.clashes.get(table);
    if (!open) return;
    const rest = new Map([...open].filter(([, c]) => !done(c)));
    const all = new Map(this.clashes);
    if (rest.size > 0) all.set(table, rest);
    else all.delete(table);
    this.clashes = all;
  }

  /** 어긋난 것에서 어느 쪽을 쓸지 */
  resolveClash(table: string, c: Clash, which: 'mine' | 'saved'): void {
    const t = this.#table(table);
    this.#unclash(table, (x) => clashKey(x) === clashKey(c));
    if (!t) return;
    const saved = own(this.#savedTables, table);
    const next = tidyTable(settleClash(t, c, which), saved);
    this.#put(this.blocks, { ...this.tables, [table]: next });
    // 되돌려도 고른 것은 바뀌지 않는다
    this.#pastTables((past, id) => (id === table ? tidyTable(pinTable(past, next, [c]), saved) : past));
    this.#changed(0);
  }

  /** 이 블럭들에 올리는 중인 것이 있는지 */
  uploading(ids: readonly string[]): boolean {
    return this.blocks.some((b) => ids.includes(b.id) && (upsOf(b).length > 0 || (b.t === 'table' && upsIn(this.#table(b.table) ?? NO_TABLE).length > 0)));
  }

  /** 다 올렸다 */
  uploaded(up: string, file: StoredFile): void {
    const at = this.blocks.find((b) => upsOf(b).includes(up));
    const cell = this.#heldCell;
    const inCell = cell !== null && cellUps(cellOf(this.#table(cell.table) ?? NO_TABLE, cell.row, cell.col)).includes(up);
    // 조합 중인 글은 다시 그리면 조합이 끊긴다
    if (inCell || (at && at.id === this.#held)) this.#arrived.set(up, file);
    else this.#land(up, file);
  }

  #land(up: string, file: StoredFile): void {
    this.#arrived.delete(up);
    const after = this.around?.();
    this.#knowFile(file);
    const inTable = (t: Table): Table => mapContent(t, (c) => (cellUps(c).includes(up) ? c.map((p): Piece => (typeof p !== 'string' && 'up' in p && p.up === up ? { file: file.id } : p)) : c));
    this.#past((blocks) => landed(blocks, up, file.id, file));
    this.#pastTables(inTable);
    uploads.forget(up);
    this.#put(landed(this.blocks, up, file.id, file), mapTables(this.tables, inTable));
    after?.();
    this.#changed(0);
    if (uploads.open(this).length === 0) this.#onlanded();
  }

  /** 그사이 지워진 파일을 뺀다. 뺀 것이 있으면 true */
  #dropFiles(gone: readonly string[]): boolean {
    const saved = new Map(this.#saved.map((b) => [b.id, b]));
    const without = (blocks: readonly Block[]): Block[] =>
      blocks.flatMap((b): Block[] => {
        if (b.t === 'file' && gone.includes(b.file)) return saved.has(b.id) ? [saved.get(b.id) as Block] : [];
        if (!('c' in b)) return [b];
        const c = b.c.filter((p) => typeof p === 'string' || !('file' in p) || !gone.includes(p.file));
        return [c.length === b.c.length ? b : ({ ...b, c: tidy(c) } as Block)];
      });
    const inTable = (t: Table): Table =>
      mapContent(t, (c) => {
        const kept = c.filter((p) => typeof p === 'string' || !('file' in p) || !gone.includes(p.file));
        return kept.length === c.length ? c : tidy(kept);
      });
    const next = without(this.blocks);
    const tables = mapTables(this.tables, inTable);
    if (tables === this.tables && next.length === this.blocks.length && next.every((b, i) => b === this.blocks[i])) return false;
    const after = this.around?.();
    this.#past(without);
    this.#pastTables(inTable);
    this.#put(next, tables);
    after?.();
    toast.show('그사이 지워진 파일이 있어서 빼고 저장했어요.');
    return true;
  }

  /** 새 하위 페이지가 저장됐는지 */
  born(page: string): boolean {
    return !this.#births.has(page);
  }

  know(name: PageName): void {
    this.page = { ...this.page, pages: { ...this.page.pages, [name.id]: name } };
  }

  setTitle(title: string): void {
    const line = oneLine([clean(title)])[0] as string;
    this.title = [...line].slice(0, MAX_TITLE).join('');
    this.#changed(TYPING);
  }

  setIcon(icon: string): void {
    this.icon = icon;
    this.#changed(0);
  }

  undo(): Target {
    return this.#travel(this.#undo, this.#redo);
  }

  redo(): Target {
    return this.#travel(this.#redo, this.#undo);
  }

  #travel(from: Step[], to: Step[]): Target {
    for (;;) {
      const step = from.pop();
      if (!step) return null;
      // 고르지 않은 충돌은 그대로 둔다
      const keep = new Set(this.conflicts.keys());
      const blocks = keep.size > 0 ? pin(step.blocks, this.blocks, keep) : step.blocks;
      const tables = mapTables(this.tables, (now, id) => {
        const past = own(step.tables, id);
        if (!past || past === now) return now;
        const next = tidyTable(pinTable(past, now, this.clashes.get(id)?.values() ?? []), own(this.#savedTables, id));
        return sameTable(next, now) ? now : next;
      });
      // 다른 곳의 변경을 얹으니 달라질 것이 없다
      if (tables === this.tables && sameBlocks(blocks, this.blocks)) continue;
      to.push({ blocks: this.blocks, tables: this.tables, caret: this.caret });
      this.#group = { id: '', at: 0 };
      this.#put(blocks, tables);
      this.#changed(0);
      const { caret } = step;
      return caret && this.get(caret.id) ? caret : null;
    }
  }

  /** 충돌에서 어느 쪽을 쓸지 */
  resolve(id: string, which: 'mine' | 'saved'): Target {
    const c = this.conflicts.get(id);
    const b = this.get(id);
    this.conflicts = new Map([...this.conflicts].filter(([k]) => k !== id));
    if (!c || !b) return null;
    let to: Block | null = b;
    // 지워진 블럭의 id 는 다른 곳에 남아 있을 수 있다
    if (which === 'mine') to = c.saved ? b : { ...b, id: newId('b'), rev: '' };
    else to = c.saved && keepUps(b, c.saved);
    this.#put(this.#replace(id, ...(to ? [to] : [])));
    // 되돌려도 고른 것은 바뀌지 않는다
    const keep = new Set(to ? [to.id] : []);
    this.#past((blocks) => pin(blocks.filter((x) => x.id !== id || to?.id === id), this.blocks, keep));
    this.#changed(0);
    return to ? { id: to.id, at: -1 } : null;
  }

  resolveTitle(which: 'mine' | 'saved'): void {
    if (which === 'saved') this.title = this.titleConflict ?? this.title;
    this.titleConflict = null;
    this.#changed(0);
  }

  // 저장

  /** 이 블럭의 글이 모두 저장됐으면 그 해시 */
  savedRev(id: string): string | null {
    const [saved, mine] = [this.#saved.find((b) => b.id === id), this.get(id)];
    return saved && mine && keyOf(saved) === keyOf(mine) ? saved.rev : null;
  }

  /** 아직 저장하지 못한 것이 있는지 */
  get dirty(): boolean {
    return this.#ops().length > 0 || this.#undecided;
  }

  /** 내 것과 저장된 것 가운데 아직 정하지 못한 것이나 올리는 중인 것이 있는지 */
  get #undecided(): boolean {
    return this.conflicts.size > 0 || this.clashes.size > 0 || this.titleConflict !== null || this.#late !== null || this.#lateCell !== null || uploads.open(this).length > 0;
  }

  /** 페이지 이름이 이 페이지에 보이는지 */
  mentions(page: string): boolean {
    return Object.hasOwn(this.page.pages, page) || this.page.path.some((p) => p.id === page);
  }

  /** 글을 조합하는 동안 그 블럭과 칸은 다시 읽어도 바꾸지 않는다 */
  hold(id: string, cell: CellAt | null = null): void {
    this.#held = id;
    this.#heldCell = cell;
  }

  release(id: string): void {
    if (this.#held !== id) return;
    this.#held = null;
    this.#heldCell = null;
    for (const [up, file] of [...this.#arrived]) this.#land(up, file);
    if (this.#owed) void this.refresh().catch(() => undefined);
  }

  #tableOps(): TableOp[] {
    return Object.entries(this.#savedTables).flatMap(([id, saved]) => {
      const mine = this.#table(id);
      if (!mine || mine === saved) return [];
      const skip: Clash[] = [...(this.clashes.get(id)?.values() ?? [])];
      let from = saved;
      const late = this.#lateCell?.at.table === id ? this.#lateCell : null;
      if (late) {
        const { row, col } = late.at;
        // 조합하는 동안 다른 곳에서 지운 행과 열의 곁에는 놓을 수 없다
        const gone: Clash[] = [...(late.noRow ? [{ what: 'row', row } as const] : []), ...(late.noCol ? [{ what: 'col', col } as const] : [])];
        from = undecided(from, from, gone);
        skip.push(...gone, { what: 'cell', row, col, saved: undefined });
      }
      return diffTable(id, from, undecided(mine, saved, skip));
    });
  }

  #ops(): AnyOp[] {
    // 조합하는 동안 다른 곳에서 지운 블럭의 곁에는 놓을 수 없다
    const there = (list: readonly Block[]): readonly Block[] => (this.#lateGone ? list.filter((b) => b.id !== this.#late) : list);
    const saved = new Map(this.#saved.map((b) => [b.id, b]));
    // 정하지 못한 것은 보내지 않는다
    const mine = this.blocks.flatMap((b) => {
      if (b.t === 'upload') return [];
      return this.conflicts.has(b.id) || b.id === this.#late ? (saved.get(b.id) ?? []) : [b];
    });
    const ops: AnyOp[] = [...this.#tableOps().map((o) => this.#withPages(o)), ...diff(there(this.#saved), there(mine), this.#births)];
    if (this.#late === 'title') return ops;
    const title = this.titleConflict === null ? this.title.trim() : this.#head.title;
    if (title !== this.#head.title || this.icon !== this.#head.icon) {
      ops.unshift({ op: 'head', rev: this.#head.rev, title, icon: this.icon });
    }
    return ops;
  }

  #remember(ops: readonly AnyOp[]): void {
    for (const o of tableOps(ops)) {
      const all = this.#sentCells.get(o.table) ?? new Map<string, Set<string>>();
      this.#sentCells.set(o.table, all);
      const add = (key: string, v: CellValue | null | undefined): void => void all.set(key, (all.get(key) ?? new Set()).add(cellKey(v ?? undefined)));
      if (o.op === 'cell') add(`${o.row} ${o.col}`, o.value);
      else if (o.op === 'row_insert') {
        const { id, ...cells } = o.row;
        add(id, null);
        for (const [col, v] of Object.entries(cells)) add(`${id} ${col}`, v as CellValue);
      } else if (o.op === 'col_insert') {
        add(o.col.id, null);
        for (const [row, v] of Object.entries(o.cells)) add(`${row} ${o.col.id}`, v);
      }
    }
    for (const o of ops) {
      if (!('op' in o)) continue;
      if (o.op === 'head') this.#sentTitle = o.title as string;
      if (o.op !== 'insert' && o.op !== 'set') continue;
      const b = o.block as unknown as Block;
      this.#sent.set(b.id, (this.#sent.get(b.id) ?? new Set()).add(keyOf(b)));
    }
  }

  #changed(wait: number): void {
    this.touched = true;
    if (this.state === 'rejected') this.state = 'idle';
    if (this.state === 'gone') return;
    // 글자를 쓰는 중에 미룬 것보다 이른 저장은 앞당긴다
    if (this.#tries > 0 && this.state === 'failed') return;
    this.#later(wait);
  }

  #later(wait: number): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.flush(), wait);
  }

  /** 한 번에 하나씩 */
  #lock<T>(run: () => Promise<T>): Promise<T> {
    const next = this.#queue.then(run);
    this.#queue = next.catch(() => undefined);
    return next;
  }

  /** 모두 저장했으면 true */
  flush(): Promise<boolean> {
    clearTimeout(this.#timer);
    this.#timer = undefined;
    return this.#lock(async () => {
      const done = await this.#save();
      if (!this.#stale || this.#timer !== undefined || this.#closed || this.state === 'gone') return done;
      await this.#again();
      return done && !this.#undecided;
    });
  }

  /** 알림을 받고 다시 읽는다 */
  async #again(): Promise<void> {
    this.#stale = false;
    try {
      await this.#pull();
    } catch (e) {
      if (e instanceof ApiError && e.status === 404) this.#onlost();
    }
  }

  async #save(): Promise<boolean> {
    if (this.#closed || this.state === 'gone') return false;
    for (let merges = 0; ; ) {
      const ops = batch(this.#ops());
      if (ops.length === 0) {
        if (this.state !== 'rejected') this.state = 'idle';
        this.#tries = 0;
        return !this.#undecided;
      }
      this.state = 'saving';
      const births = [...this.#births];
      this.#remember(ops);
      try {
        const res = await api<Saved>(`/api/pages/${this.id}/ops`, { method: 'POST', body: JSON.stringify({ ops }) });
        this.#tries = 0;
        if (network.down) void network.check();
        const named = ops.find((o) => 'op' in o && o.op === 'head') as (Head & Record<string, unknown>) | undefined;
        const before = this.#head.rev;
        if (named) this.#head = { title: named.title, icon: named.icon, rev: res.head };
        this.#rev = res.rev;
        this.#saved = applied(this.#saved, ops.filter((o) => !('table' in o) && 'op' in o && o.op !== 'head') as Op[], res.revs);
        const mixed = this.#applyTables(tableOps(ops), res.tables);
        this.#sent.clear();
        this.#sentCells.clear();
        this.#sentTitle = null;
        const inCells = new Set(tableOps(ops).flatMap((o) => Object.keys(o.pages ?? {})));
        for (const [id] of births) if (inCells.has(id) || this.#saved.some((b) => b.t === 'page' && b.page === id)) this.#births.delete(id);
        if (named || births.length > 0) this.#onnames();
        const theirs = mixed || (!named && res.head !== before) || Object.keys(res.revs).length !== this.#saved.length || this.#saved.some((b) => res.revs[b.id] !== b.rev);
        if (theirs) await this.#pull();
        if (this.#timer !== undefined) {
          // 보내는 동안 더 쓴 글은 멈추면 보낸다
          this.state = 'idle';
          return false;
        }
      } catch (e) {
        if (!(e instanceof ApiError)) throw e;
        if (e.status === 409 && merges++ < MAX_MERGES) {
          const pulled = await this.#pull().catch(() => false);
          if (pulled) continue;
        }
        if (e.code === 'missing_files' && merges++ < MAX_MERGES && this.#dropFiles(e.body.files as string[])) continue;
        return this.#fail(e);
      }
    }
  }

  /** 저장한 표의 연산을 얹는다. 그사이 다른 곳의 변경이 섞였으면 true */
  #applyTables(ops: readonly TableOp[], revs: Saved['tables']): boolean {
    let mixed = false;
    this.#savedTables = mapTables(this.#savedTables, (t, id) => {
      const got = own(revs, id);
      const mine = ops.filter((o) => o.table === id);
      if (!got || got.was !== t.rev) mixed = true;
      return mine.length > 0 ? appliedTable(t, mine, got && got.was === t.rev ? got.rev : '') : t;
    });
    return mixed;
  }

  #fail(e: ApiError): false {
    if (e.status === 404) this.lose();
    else if (e.status === 400 || e.status === 413 || e.status === 422) this.state = 'rejected';
    else {
      this.state = 'failed';
      if (e.status === 0 || e.status >= 500) void network.check();
      if (e.status !== 401) {
        this.#later(RETRIES[Math.min(this.#tries, RETRIES.length - 1)] as number);
        this.#tries += 1;
      }
    }
    return false;
  }

  /** 저장된 것을 다시 읽어 합친다. rev 가 있으면 이미 본 것은 읽지 않는다 */
  refresh(rev?: string): Promise<void> {
    // 쓰는 중이면 저장한 뒤에 읽는다. 쓰던 자리에 다른 글이 끼어들지 않는다
    if (this.#timer !== undefined) {
      this.#stale = true;
      return Promise.resolve();
    }
    return this.#lock(async () => {
      if (this.#closed || this.state === 'gone' || (rev !== undefined && rev === this.#rev)) return;
      this.#stale = false;
      await this.#pull();
    });
  }

  async #pull(): Promise<boolean> {
    const page = await api<Page>(`/api/pages/${this.id}`);
    if (page.blocks === null) {
      this.lose();
      return false;
    }
    const away = await this.#sendAway(page);
    // 여기부터는 기다리지 않는다. 그사이 쓴 글을 덮지 않는다
    const base = this.#saved;
    const held = this.#held;
    const got = held === null || held === 'title' ? null : withhold(base, page.blocks, held, this.#sent.get(held));
    const saved = got?.blocks ?? page.blocks;
    const merged = merge(base, this.blocks, saved, this.conflicts, this.#sent, this.writing);
    const before = this.#savedTables;
    const tables = this.#pullTables(page);
    const was = this.#head;
    const after = this.around?.();
    // 아직 저장하지 않은 글이 가리키는 이름도 남긴다
    this.#adopt({ ...page, blocks: saved, pages: { ...this.page.pages, ...page.pages }, files: { ...this.page.files, ...page.files }, users: { ...this.page.users, ...page.users } });
    this.#late = got?.late ? held : null;
    this.#lateGone = got?.gone ?? false;
    this.#owed = (got?.late ?? false) || (got?.moved ?? false);
    this.#savedTables = tables.saved;
    this.#lateCell = tables.late;
    this.#owed ||= tables.owed;
    // 되돌려도 다른 곳의 변경은 남게 한다
    if (merged.changed) this.#past((past) => rebase(base, past, saved));
    this.#pastSteps((s) => ({
      ...s,
      tables: mapTables(tables.saved, (now, id) => {
        const [was, past] = [own(before, id), own(s.tables, id)];
        return !was || !past ? now : tables.changed.has(id) ? rebaseTable(was, past, now) : past;
      }),
    }));
    this.conflicts = merged.conflicts;
    this.clashes = tables.clashes;
    this.#put(merged.blocks, tables.mine);
    if (tables.lost || !away) toast.show('다른 기기에서 지우거나 바꾼 것이라 넣지 못한 것이 있어요.');
    this.#retitle(page, was);
    after?.();
    return true;
  }

  #pullTables(page: Page): PulledTables {
    const out: PulledTables = { saved: {}, mine: {}, clashes: new Map(), changed: new Set(), late: null, owed: false, lost: false };
    const saved: Record<string, Table> = {};
    const mine: Record<string, Table> = {};
    const clashes = new Map<string, Clashes>();
    for (const [id, got] of Object.entries(readable(page))) {
      const [base, my] = [own(this.#savedTables, id), this.#table(id)];
      const open = this.clashes.get(id) ?? new Map<string, Clash>();
      if (!base || !my) {
        saved[id] = mine[id] = got;
        continue;
      }
      let now = got;
      const cell = this.#heldCell?.table === id ? this.#heldCell : null;
      if (cell) {
        const w = withholdCell(base, got, cell, this.#sentCells.get(id)?.get(`${cell.row} ${cell.col}`));
        if (w.late) out.late = { at: cell, noRow: w.noRow, noCol: w.noCol };
        out.owed ||= w.late || w.moved;
        // 받지 않은 것이 있으면 저장된 표와 다르다
        now = w.late || w.moved ? { ...w.table, rev: '' } : w.table;
      }
      saved[id] = now;
      if (base.rev === now.rev && now.rev !== '') {
        mine[id] = my;
        if (open.size > 0) clashes.set(id, open);
        continue;
      }
      const writing = this.writingCell?.table === id ? this.writingCell : null;
      const m = mergeTable(base, my, now, open, this.#sentCells.get(id) ?? new Map(), writing);
      mine[id] = m.table;
      if (m.clashes.size > 0) clashes.set(id, m.clashes);
      if (m.changed) out.changed.add(id);
      out.lost ||= m.lost;
    }
    return { ...out, saved, mine, clashes };
  }

  /** 이 페이지에 없는 표에 남은 것을 보낸다. 옮겨진 표는 받는다. 지워진 표라 보내지 못하면 false */
  async #sendAway(page: Page): Promise<boolean> {
    const ops = this.#tableOps().filter((o) => !Object.hasOwn(page.tables, o.table));
    if (ops.length === 0) return true;
    try {
      await api(`/api/pages/${this.id}/ops`, { method: 'POST', body: JSON.stringify({ ops: batch(ops) }) });
      return ops.length <= MAX_OPS;
    } catch (e) {
      if (e instanceof ApiError && e.status === 409) return false;
      throw e;
    }
  }

  #retitle(page: Page, was: Head & { rev: string }): void {
    if (this.#held === 'title' && page.head !== was.rev && page.title !== this.#sentTitle) {
      this.#head = was;
      this.#late = 'title';
      this.#owed = true;
      return;
    }
    const title = this.title.trim();
    const theirs = page.title !== was.title && page.title !== this.#sentTitle;
    if (title === page.title) this.titleConflict = null;
    else if (title === was.title) this.title = page.title;
    else if (theirs || this.titleConflict !== null) this.titleConflict = page.title;
    if (this.icon === was.icon) this.icon = page.icon;
  }

  // 페이지 밖으로

  /** 다른 페이지로 옮긴다. 옮기지 못하면 ApiError */
  async send(ids: readonly string[], to: string): Promise<boolean> {
    if (!(await this.flush()) && this.#ops().length > 0) return false;
    return this.#lock(async () => {
      await this.#batch(ids, (id) => [{ op: 'send', id, to }]);
      return true;
    });
  }

  /** 하위 페이지와 표를 블럭과 함께 지운다. 지우지 못하면 ApiError */
  async destroy(ids: readonly string[]): Promise<boolean> {
    if (!(await this.flush()) && this.#ops().length > 0) return false;
    return this.#lock(async () => {
      const revs = new Map(this.#saved.map((b) => [b.id, b.rev]));
      await this.#batch(ids, (id) => (revs.has(id) ? [{ op: 'remove', id, rev: revs.get(id) as string }] : []));
      return true;
    });
  }

  async #batch(ids: readonly string[], op: (id: string) => Record<string, unknown>[]): Promise<void> {
    for (let i = 0; i < ids.length; i += MAX_OPS) {
      const part = ids.slice(i, i + MAX_OPS);
      const ops = part.flatMap(op);
      if (ops.length > 0) await api(`/api/pages/${this.id}/ops`, { method: 'POST', body: JSON.stringify({ ops }) });
      this.#gone(part);
    }
  }

  #gone(ids: readonly string[]): void {
    this.touched = true;
    const gone = this.blocks.flatMap((b) => (b.t === 'table' && ids.includes(b.id) ? [b.table] : []));
    const rest = (tables: Tables): Tables => Object.fromEntries(Object.entries(tables).filter(([id]) => !gone.includes(id)));
    this.#saved = this.#saved.filter((b) => !ids.includes(b.id));
    this.#savedTables = rest(this.#savedTables);
    this.#put(this.blocks.filter((b) => !ids.includes(b.id)), rest(this.tables));
    this.clashes = new Map([...this.clashes].filter(([id]) => !gone.includes(id)));
    this.conflicts = new Map([...this.conflicts].filter(([k]) => !ids.includes(k)));
    this.#forget();
    this.#onnames();
  }

  /** 연결이 돌아오면 이어서 보낸다 */
  resume(): void {
    this.#tries = 0;
    uploads.resume(this);
    if (this.state === 'failed' || this.#ops().length > 0) void this.flush();
  }

  /** 화면이 사라진다. 답을 기다리지 않고 보낸다 */
  hide(): void {
    const ops = batch(this.#ops());
    const post = (path: string, body?: string): void => {
      void api(`/api/pages/${this.id}/${path}`, { method: 'POST', body, keepalive: true }).catch(() => undefined);
    };
    if (ops.length > 0 && this.state !== 'gone') {
      this.#remember(ops);
      post('ops', JSON.stringify({ ops }));
    }
    if (this.touched) post('leave');
  }

  /** 지워졌거나 열 수 없게 된 페이지 */
  lose(): void {
    this.state = 'gone';
    uploads.drop(this);
  }

  close(): void {
    this.#closed = true;
    uploads.drop(this);
    clearTimeout(this.#timer);
  }
}
