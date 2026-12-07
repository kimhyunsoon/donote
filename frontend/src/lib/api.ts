import { session } from '../stores/session.svelte';
import { TAB } from './tab';

/** 화면에 그대로 보여도 되는 문구만 담는다 */
export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
    /** 서버가 준 오류 이름. 화면에 내지 않는다 */
    readonly code = '',
    /** 서버가 준 나머지 값 */
    readonly body: Readonly<Record<string, unknown>> = {},
  ) {
    super(message);
  }
}

async function bodyOf(res: Response): Promise<Record<string, unknown>> {
  try {
    const body: unknown = await res.json();
    return typeof body === 'object' && body !== null ? (body as Record<string, unknown>) : {};
  } catch {
    return {};
  }
}

// fetch 래퍼: 세션 쿠키를 보내고, 로그인이 풀리면 로그인 화면으로 바꾼다
export async function api<T>(path: string, init?: RequestInit): Promise<T> {
  // Content-Type 은 JSON 문자열 본문이 있을 때만 붙인다.
  // 빈 본문에 붙이면 서버가 400 을 주고, FormData 는 브라우저가 boundary 를 넣어야 한다
  const jsonBody = typeof init?.body === 'string';
  let res: Response;
  try {
    res = await fetch(path, {
      credentials: 'same-origin',
      ...init,
      // 고친 탭에는 서버가 알리지 않는다
      headers: { ...(jsonBody && { 'Content-Type': 'application/json' }), ...(init?.method !== undefined && { 'X-Tab': TAB }) },
    });
  } catch {
    throw new ApiError(0, '서버에 연결할 수 없어요.');
  }
  if (res.status === 401 && path !== '/api/auth/login') session.expire();
  if (!res.ok) {
    const body = await bodyOf(res);
    throw new ApiError(res.status, '요청을 처리하지 못했어요. 잠시 뒤 다시 시도해 주세요.', String(body.error ?? ''), body);
  }
  return (await res.json()) as T;
}
