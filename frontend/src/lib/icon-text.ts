import { emojiChar, emojiNamed, emojiOf } from '../icons/emoji';
import type { Piece } from './page';
import { tidy } from './pieces';

// 글 속 아이콘은 복사하면 이모지 글자가 된다. 붙여 넣은 글의 앱에 있는 이모지 글자와 :이름: 은 아이콘이 된다

const CODE = /:([a-z0-9-]{1,40}):/g;
const graphemes = new Intl.Segmenter(undefined, { granularity: 'grapheme' });

/** 복사할 때의 글. 모르는 이름이면 :이름: */
export function iconCode(name: string): string {
  const known = emojiOf(name);
  return known ? emojiChar(known) : `:${name}:`;
}

function emojis(text: string): Piece[] {
  const out: Piece[] = [];
  let plain = '';
  for (const { segment } of graphemes.segment(text)) {
    const name = /\p{Extended_Pictographic}|\p{Regional_Indicator}|⃣/u.test(segment) ? emojiNamed(segment) : null;
    if (name === null) {
      plain += segment;
      continue;
    }
    out.push(plain, { icon: name });
    plain = '';
  }
  out.push(plain);
  return out;
}

/** 앱에 없는 이름과 글자는 글자로 둔다 */
export function withIcons(text: string): Piece[] {
  const out: Piece[] = [];
  let at = 0;
  for (const m of text.matchAll(CODE)) {
    const name = emojiOf(m[1] as string);
    if (name === null) continue;
    out.push(...emojis(text.slice(at, m.index)), { icon: name });
    at = m.index + m[0].length;
  }
  out.push(...emojis(text.slice(at)));
  return tidy(out);
}
