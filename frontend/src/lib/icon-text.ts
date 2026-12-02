import { PAGE_ICONS } from '../icons';
import type { Piece } from './page';
import { tidy } from './pieces';

// 글 속 아이콘은 복사하면 :이름: 이 되고, 붙여 넣은 글의 :이름: 은 아이콘이 된다

const CODE = /:([a-z0-9-]{1,40}):/g;

export function iconCode(name: string): string {
  return `:${name}:`;
}

/** 앱에 없는 이름은 글자로 둔다 */
export function withIcons(text: string): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const m of text.matchAll(CODE)) {
    const name = m[1] as string;
    if (!Object.hasOwn(PAGE_ICONS, name)) continue;
    out.push(text.slice(at, m.index), { icon: name });
    at = m.index + m[0].length;
  }
  out.push(text.slice(at));
  return tidy(out);
}
