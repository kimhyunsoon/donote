// 링크 주소 읽기. backend/src/docs/target.rs 와 같은 규칙이다.
// 검사기를 지난 문서도 믿지 않고, 여기서 알아본 것만 누를 수 있게 한다
export type Target =
  | { type: 'doc'; path: string }
  | { type: 'file'; id: string }
  | { type: 'web'; url: string }
  | { type: 'none' };

const WEB = /^https?:\/\/[^\s/]/i;

export function targetOf(dest: string): Target {
  if (dest.startsWith('file:')) return { type: 'file', id: dest.slice(5) };
  if (dest.startsWith('/') && !dest.startsWith('//')) {
    try {
      return { type: 'doc', path: decodeURIComponent(dest.split('#')[0] ?? '').normalize('NFC') };
    } catch {
      return { type: 'none' };
    }
  }
  if (WEB.test(dest) || /^mailto:/i.test(dest)) return { type: 'web', url: dest };
  return { type: 'none' };
}
