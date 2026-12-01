import type { StoredFile } from './files';
import { TAB } from './tab';

/** 이만큼 나아가지 않으면 끊긴 것으로 본다 */
const STALLED = 60_000;

/** status 가 0 이면 연결이 끊겼다 */
export interface Sent {
  status: number;
  code: string;
  file: StoredFile | null;
}

// fetch 는 올리는 중의 진행을 알려 주지 않는다
/** 파일 하나를 올린다. 멈추면 답하지 않는다 */
export function send(file: File, onprogress: (part: number) => void, onend: (sent: Sent) => void): () => void {
  const x = new XMLHttpRequest();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const watch = (): void => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      x.abort();
      onend({ status: 0, code: '', file: null });
    }, STALLED);
  };
  const end = (status: number): void => {
    clearTimeout(timer);
    let body: Record<string, unknown> = {};
    try {
      body = JSON.parse(x.responseText) as Record<string, unknown>;
    } catch {
      // 서버가 아닌 곳의 답에는 값이 없다
    }
    const ok = status === 201 && typeof body.id === 'string';
    onend({ status: status === 201 && !ok ? 502 : status, code: String(body.error ?? ''), file: ok ? (body as unknown as StoredFile) : null });
  };
  x.upload.onprogress = (e) => {
    watch();
    if (e.lengthComputable && e.total > 0) onprogress(e.loaded / e.total);
  };
  x.onload = () => end(x.status);
  x.onerror = () => end(0);
  x.open('POST', '/api/files');
  x.setRequestHeader('X-Tab', TAB);
  const body = new FormData();
  body.append('file', file, file.name);
  watch();
  x.send(body);
  return () => {
    clearTimeout(timer);
    x.abort();
  };
}

/** 파일 고르기 창을 연다. 고르지 않으면 빈 목록 */
export function pickFiles(): Promise<File[]> {
  return new Promise((done) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.addEventListener('change', () => done([...(input.files ?? [])]));
    input.addEventListener('cancel', () => done([]));
    input.click();
  });
}
