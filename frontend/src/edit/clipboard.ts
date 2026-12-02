import { newId, ownsDocument } from '../lib/blocks';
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
      if ('user' in p) return `@${users.name(names.users, p.user) ?? ''}`;
      if ('page' in p) return titleOf(own(names.pages, p.page) ?? { title: '' });
      if ('file' in p) return own(names.files, p.file)?.name ?? '';
      if ('icon' in p) return iconCode(p.icon);
      return 'remind' in p ? p.remind.replace('T', ' ') : '';
    })
    .join('');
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
