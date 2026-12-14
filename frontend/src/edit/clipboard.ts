import { newId, ownsDocument } from '../lib/blocks';
import { isLang } from '../lib/code.svelte';
import { settled } from '../lib/pieces';
import { iconCode } from '../lib/icon-text';
import { marksOf } from '../lib/outline';
import { users } from '../stores/users.svelte';
import { own, titleOf, type Block, type Page, type Piece } from '../lib/page';

type Names = Pick<Page, 'pages' | 'files' | 'users'>;

// 이 화면에서 복사한 블럭. 클립보드의 글이 그대로면 종류까지 붙여 넣는다
let copied: { text: string; blocks: Block[]; names: Names } | null = null;

/** 글자로 옮긴 글. 글 속 아이콘은 :이름: 이 된다 */
export function plain(pieces: readonly Piece[], names: Names): string {
  return pieces
    .map((p) => {
      if (typeof p === 'string') return p;
      if ('s' in p) return p.s;
      if ('user' in p) return `@${users.name(names.users, p.user) ?? ''}`;
      if ('page' in p) return titleOf(own(names.pages, p.page) ?? { title: '' });
      if ('child' in p) return titleOf(own(names.pages, p.child) ?? { title: '' });
      if ('file' in p) return own(names.files, p.file)?.name ?? '';
      if ('icon' in p) return iconCode(p.icon);
      return 'remind' in p ? p.remind.replace('T', ' ') : '';
    })
    .join('');
}

// 글 칸에서 복사한 서식 있는 글. 클립보드의 글이 그대로면 서식까지 붙여 넣는다
let copiedPieces: { text: string; pieces: Piece[] } | null = null;

export function rememberPieces(text: string, pieces: readonly Piece[]): void {
  // 칸이 가진 페이지는 한 칸에만 있을 수 있어 붙여 넣으면 그 페이지를 가리키는 참조가 된다
  copiedPieces = { text, pieces: pieces.map((p): Piece => (typeof p !== 'string' && 'child' in p ? { page: p.child } : p)) };
}

/** 이 글을 이 화면의 글 칸에서 복사했으면 그 조각 */
export function piecesFor(text: string): Piece[] | null {
  return copiedPieces && copiedPieces.text === text.replace(/\r\n?/g, '\n') ? [...copiedPieces.pieces] : null;
}

/** 클립보드에 넣을 글 */
export function copy(blocks: readonly Block[], names: Names): string {
  const marks = marksOf(blocks);
  const line = (b: Block, marker: string): string => {
    if (b.t === 'page' || b.t === 'pageref') return titleOf(own(names.pages, b.page) ?? { title: '' });
    if (b.t === 'file') return own(names.files, b.file)?.name ?? '';
    if (!('c' in b)) return '';
    const body = plain(b.c, names);
    if (b.t === 'bullet') return `- ${body}`;
    if (b.t === 'number') return `${marker} ${body}`;
    if (b.t === 'check') return `[${b.on ? 'x' : ' '}] ${body}`;
    return body;
  };
  const text = blocks.map((b, i) => '  '.repeat(marks[i]?.depth ?? 0) + line(b, marks[i]?.marker ?? '')).join('\n');
  copied = { text, blocks: [...blocks], names: { pages: names.pages, files: names.files, users: names.users } };
  return text;
}

/** 붙여 넣은 글을 나눈 것. code 는 코드 블럭이 되고 text 는 줄마다 블럭이 된다 */
export type Part = { code: string; lang?: string } | { text: string };

/** 울타리를 여는 줄과 닫는 줄 */
const OPEN = /^( *)(`{3,})\s*([^`\s]*)\s*$/;
const CLOSE = /^ *(`{3,})\s*$/;

/** 마크다운의 ``` 울타리와 HTML 의 <pre> 를 코드로 나눈다. 코드가 없으면 null */
export function codeParts(text: string, html = ''): Part[] | null {
  const lines = withFences(text.replace(/\r\n?/g, '\n'), html).split('\n');
  const out: Part[] = [];
  let words: string[] = [];
  let code: { indent: number; fence: string; lang: string; lines: string[] } | null = null;
  const flush = (): void => {
    const t = words.join('\n').replace(/^\n+|\n+$/g, '');
    if (t !== '') out.push({ text: t });
    words = [];
  };
  const close = (): void => {
    if (!code) return;
    const lang = code.lang.toLowerCase();
    out.push({ code: code.lines.join('\n'), ...(isLang(lang) && { lang }) });
    code = null;
  };
  for (const line of lines) {
    if (code) {
      const end = CLOSE.exec(line);
      if (end && (end[1] as string).length >= code.fence.length) close();
      else code.lines.push(line.replace(new RegExp(`^ {0,${code.indent}}`), ''));
      continue;
    }
    const m = OPEN.exec(line);
    if (!m) {
      words.push(line);
      continue;
    }
    flush();
    code = { indent: (m[1] as string).length, fence: m[2] as string, lang: m[3] as string, lines: [] };
  }
  close();
  flush();
  return out.some((p) => 'code' in p) ? out : null;
}

/** HTML 의 <pre> 에 든 글을 글자 속에서 찾아 울타리로 감싼다 */
function withFences(text: string, html: string): string {
  if (!/<pre[\s>]/i.test(html)) return text;
  const doc = new DOMParser().parseFromString(html, 'text/html');
  let out = '';
  let rest = text;
  for (const pre of doc.querySelectorAll('pre')) {
    const body = (pre.textContent ?? '').replace(/\r\n?/g, '\n').replace(/\n+$/, '');
    const at = body === '' ? -1 : rest.indexOf(body);
    if (at < 0) continue;
    const named = [pre, ...pre.querySelectorAll('code')].map((el) => /(?:^|\s)(?:language|lang)-([\w+#-]+)/.exec(el.className)?.[1]).find((l) => l !== undefined);
    const before = rest.slice(0, at);
    out += `${before}${before === '' || before.endsWith('\n') ? '' : '\n'}\`\`\`${named ?? ''}\n${body}\n\`\`\`\n`;
    rest = rest.slice(at + body.length).replace(/^\n/, '');
  }
  return out + rest;
}

/** 붙여 넣을 블럭. 하위 페이지는 참조가 되고 표는 빠진다 */
export function pasted(text: string): { blocks: Block[]; names: Names } | null {
  if (!copied || text.replace(/\r\n?/g, '\n') !== copied.text) return null;
  const blocks = copied.blocks.flatMap((b): Block[] => {
    if (b.t === 'page') return [{ id: newId('b'), rev: '', t: 'pageref', page: b.page }];
    // 올리는 중인 것은 원래 자리에만 있다
    if (ownsDocument(b) || b.t === 'upload') return [];
    const copy = { ...b, id: newId('b'), rev: '' };
    return ['c' in copy ? { ...copy, c: settled(copy.c) } : copy];
  });
  return blocks.length > 0 ? { blocks, names: copied.names } : null;
}
