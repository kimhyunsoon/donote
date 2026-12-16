import { useFiles } from './files';

// 공유 주소로 연 화면은 로그인 없이 그 페이지와, 하위 페이지까지 공유했으면 그 아래 페이지를 그린다
const SHARE = /^#\/s\/([A-Za-z0-9_-]{32})(?:\/(p_[a-z0-9]+))?$/;

let token: string | null = null;
let deep = false;

export function shareToken(hash: string): string | null {
  return SHARE.exec(hash)?.[1] ?? null;
}

/** 주소가 가리키는 하위 페이지. 공유한 페이지 자체면 null */
export function sharePage(hash: string): string | null {
  return SHARE.exec(hash)?.[2] ?? null;
}

export function startSharing(t: string): void {
  token = t;
}

/** 이 페이지를 그리기 전에 부른다. 파일은 그 페이지 주소 아래에서 받는다 */
export function showShared(page: string | null, inner: boolean): void {
  deep = inner;
  useFiles(page ? `/api/share/${token}/pages/${page}/files/` : `/api/share/${token}/files/`);
}

/** 공유 화면인지. 공유 화면에서는 열 수 없는 페이지를 이름으로만 보인다 */
export function sharing(): boolean {
  return token !== null;
}

/** 하위 페이지까지 공유했는지. 그러면 열 수 없는 페이지는 이름도 받지 않는다 */
export function sharingDeep(): boolean {
  return deep;
}

/** 공유 화면 안에서 여는 주소. page 가 없으면 공유한 페이지 */
export function sharedHref(page?: string): string {
  return page ? `#/s/${token}/${page}` : `#/s/${token}`;
}

export function shareHref(t: string): string {
  return `${location.origin}/#/s/${t}`;
}
