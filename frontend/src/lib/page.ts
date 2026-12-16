import { emojiOf } from '../icons/emoji';
import type { ColumnType } from './columns';
import type { FileMeta } from './files';
import type { Kind } from './kinds';

/** 글 조각. up 은 올리는 중인 파일이고 저장하지 않는다 */
/** 서식 있는 글자. 켠 서식만 적는다(굵게 b, 글 속 코드 code) */
export type Styled = { s: string; b?: true; code?: true };
/** 리마인더. by 는 건 사람이고 예전 것에는 없다 */
export type Remind = { remind: string; by?: number };
/** 리마인더를 건 사람 */
export type Owner = { by?: number };

/** 로그인한 사용자가 건 것. 로그인하지 않았으면 서버가 정한다 */
export function ownedBy(user: number): Owner {
  return user > 0 ? { by: user } : {};
}
export type Piece = string | Styled | { user: number } | { page: string } | { child: string } | { file: string } | Remind | { icon: string } | { up: string } | { memory: string };

interface Base {
  id: string;
  /** 내용 해시 */
  rev: string;
  /** 들여쓰기 단계. 0 이면 키가 없다 */
  indent?: number;
}

/** toggle 의 안쪽은 뒤에 이어진 더 깊은 블럭이다 */
export type TextBlock = Base & { t: 'text' | 'bullet' | 'number' | 'toggle'; c: Piece[] };
export type HeadingBlock = Base & { t: 'heading'; level: 1 | 2 | 3; c: Piece[] };
export type CheckBlock = Base & { t: 'check'; on: boolean; c: Piece[] };
export type RemindBlock = Base & { t: 'remind'; at: string; by?: number; c: Piece[] };
/** 코드. 글은 글자 조각뿐이고 lang 은 언어 이름이다 */
export type CodeBlock = Base & { t: 'code'; lang?: string; c: Piece[] };
export type PageBlock = Base & { t: 'page'; page: string };
export type PageRefBlock = Base & { t: 'pageref'; page: string };
export type FileBlock = Base & { t: 'file'; file: string; as: 'thumb' | 'file'; w?: number };
/** 올리는 중인 파일. 화면에만 있고 저장하지 않는다 */
export type UploadBlock = Base & { t: 'upload'; up: string };
export type TableBlock = Base & { t: 'table'; view: 'table' | 'calendar'; table: string };
export type Block = TextBlock | HeadingBlock | CheckBlock | RemindBlock | CodeBlock | PageBlock | PageRefBlock | FileBlock | TableBlock | UploadBlock;

export interface Column {
  id: string;
  t: ColumnType;
  /** 자동 이름 */
  name: string;
  alias?: string;
  kinds?: Kind[];
}

export type CellValue = string | number | boolean | Piece[];

export interface Row {
  id: string;
  [col: string]: CellValue;
}

export interface Table {
  /** 내용 해시 */
  rev: string;
  cols: Column[];
  rows: Row[];
}

/** 이름만 보이는 페이지 */
export interface PageName {
  id: string;
  title: string;
  icon: string | null;
  /** 공유 화면에서 열 수 있는 페이지 */
  open?: boolean;
}

export interface Page extends PageName {
  rev: string;
  /** 마지막으로 고친 한국 시각 */
  at: string | null;
  /** 제목과 아이콘의 해시. 열 수 없는 페이지에는 없다 */
  head?: string;
  parent?: string | null;
  /** 홈에서 부모까지 */
  path: PageName[];
  /** 형식이 어긋나 열 수 없는 페이지는 null 이다 */
  blocks: Block[] | null;
  tables: Record<string, Table | null>;
  pages: Record<string, PageName>;
  files: Record<string, FileMeta>;
  users: Record<string, string>;
}

export interface PageNode extends PageName {
  broken: boolean;
  /** 제목과 아이콘의 해시. 열 수 없는 페이지면 null */
  head: string | null;
  children: PageNode[];
}

export interface Tree {
  rev: string;
  nodes: PageNode[];
}

export interface SearchHit extends PageName {
  snippet: string | null;
}

export function titleOf(p: Pick<PageName, 'title'>): string {
  return p.title || '제목 없음';
}

/** 페이지 아이콘의 이모지 이름. 모르는 이름이면 null 이고 빈 문서 모양으로 보인다 */
export function iconOf(p: Pick<PageName, 'icon'>): string | null {
  return emojiOf(p.icon);
}

export function labelOf(c: Column): string {
  return c.alias ?? c.name;
}

/** 상속된 이름을 값으로 읽지 않는다 */
export function own<T>(map: Record<string, T>, key: string): T | undefined {
  return Object.hasOwn(map, key) ? map[key] : undefined;
}

export function piecesOf(v: CellValue | undefined): Piece[] {
  return Array.isArray(v) ? v : [];
}

export function kindOf(c: Column, v: CellValue | undefined): Kind | undefined {
  return c.kinds?.find((k) => k.id === v);
}

/** 이 표의 모든 구분 */
export function kindsIn(t: Table | undefined): Kind[] {
  return (t?.cols ?? []).flatMap((c) => c.kinds ?? []);
}

/** 숫자 열의 소수 자리 수 상한. 서버와 같다 */
export const DECIMALS = 6;

export function money(n: number): string {
  return n.toLocaleString('ko-KR', { maximumFractionDigits: DECIMALS });
}

/** 숫자 칸에 넣은 글자의 수. 쉼표와 단위는 빼고 읽는다. 넣을 수 없으면 undefined */
export function numberOf(text: string): number | undefined {
  const bare = text.replace(/[,\s원₩]/g, '');
  const m = /^-?(\d*)(?:\.(\d*))?$/.exec(bare);
  if (!m || !/\d/.test(bare) || (m[2]?.length ?? 0) > DECIMALS) return undefined;
  const n = Number(bare.endsWith('.') ? bare.slice(0, -1) : bare);
  if (!Number.isFinite(n)) return undefined;
  if (Number.isInteger(n)) return Math.abs(n) > Number.MAX_SAFE_INTEGER ? undefined : n;
  return Math.abs(n) < 1e15 ? n : undefined;
}

export function sumOf(rows: readonly Row[], c: Column): number {
  const sum = rows.reduce((sum, r) => {
    const v = own(r, c.id);
    return typeof v === 'number' ? sum + v : sum;
  }, 0);
  // 소수를 더하며 생긴 끝자리 오차를 지운다
  return Number.isInteger(sum) ? sum : Number(sum.toFixed(DECIMALS));
}

/** 같은 부모 아래의 페이지. 이 페이지도 들어 있다 */
export function siblings(nodes: readonly PageNode[], id: string): readonly PageNode[] {
  if (nodes.some((n) => n.id === id)) return nodes;
  for (const n of nodes) {
    const found = siblings(n.children, id);
    if (found.length > 0) return found;
  }
  return [];
}

/** 홈에서 이 페이지까지. 없으면 빈 목록 */
export function trail(nodes: readonly PageNode[], id: string): PageNode[] {
  for (const n of nodes) {
    if (n.id === id) return [n];
    const rest = trail(n.children, id);
    if (rest.length > 0) return [n, ...rest];
  }
  return [];
}
