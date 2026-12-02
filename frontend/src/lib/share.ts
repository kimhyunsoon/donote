import { useFiles } from './files';

// 공유 주소로 연 화면은 로그인 없이 그 페이지 하나만 그린다
const SHARE = /^#\/s\/([A-Za-z0-9_-]{32})$/;

let token: string | null = null;

export function shareToken(hash: string): string | null {
  return SHARE.exec(hash)?.[1] ?? null;
}

export function startSharing(t: string): void {
  token = t;
  useFiles(`/api/share/${t}/files/`);
}

/** 공유 화면이면 다른 페이지로 가는 링크를 이름으로만 보인다 */
export function sharing(): boolean {
  return token !== null;
}

export function shareHref(t: string): string {
  return `${location.origin}/#/s/${t}`;
}
