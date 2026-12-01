// 글 칸의 DOM 을 그대로 둔 채 주소만 칠한다. 감싸면 글을 고치거나 조합할 때 끊긴다
const NAME = 'link';

function highlight(): Highlight | null {
  if (!('highlights' in CSS)) return null;
  const found = CSS.highlights.get(NAME);
  if (found) return found;
  const made = new Highlight();
  CSS.highlights.set(NAME, made);
  return made;
}

export function paintLinks(old: readonly Range[], next: readonly Range[]): void {
  const h = highlight();
  for (const r of old) h?.delete(r);
  for (const r of next) h?.add(r);
}
