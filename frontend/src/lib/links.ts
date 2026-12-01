/** 글 안의 주소. 자리는 글자 수로 센다 */
export interface Link {
  from: number;
  to: number;
  href: string;
}

// 호스트는 영문이라 바로 붙은 조사는 들어가지 않는다. 조각의 자리(U+FFFC)에서도 끊는다
const URL_LIKE = /(?<![a-z0-9@.])(?:https?:\/\/|www\.)[a-z0-9-]+(?:\.[a-z0-9-]+)*(?::\d+)?(?:[/?#][^\s<>"'`￼]*)?/gi;

/** 문장의 끝에 붙은 부호는 주소가 아니다 */
function trim(text: string): string {
  let out = text;
  for (;;) {
    const last = out.at(-1) ?? '';
    const open = { ')': '(', ']': '[', '}': '{' }[last];
    if (open ? out.split(open).length < out.split(last).length : /[.,;:!?…」』》]/.test(last)) out = out.slice(0, -1);
    else return out;
  }
}

export function linksIn(text: string): Link[] {
  if (!/https?:\/\/|www\./i.test(text)) return [];
  return [...text.matchAll(URL_LIKE)].flatMap((m) => {
    const shown = trim(m[0]);
    const href = /^www\./i.test(shown) ? `https://${shown}` : shown;
    if (!URL.canParse(href) || (/^www\./i.test(shown) && !/^www\.[a-z0-9-]+\.[a-z0-9-]/i.test(shown))) return [];
    return [{ from: m.index, to: m.index + shown.length, href }];
  });
}

/** 주소와 나머지로 나눈다 */
export function split(text: string): { text: string; href: string | null }[] {
  const out: { text: string; href: string | null }[] = [];
  let at = 0;
  for (const l of linksIn(text)) {
    if (l.from > at) out.push({ text: text.slice(at, l.from), href: null });
    out.push({ text: text.slice(l.from, l.to), href: l.href });
    at = l.to;
  }
  if (at < text.length) out.push({ text: text.slice(at), href: null });
  return out;
}
