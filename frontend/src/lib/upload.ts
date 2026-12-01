import { toast } from '../stores/toast.svelte';
import { ApiError, api } from './api';
import type { FileMeta } from './files';

const MAX_SIZE = 20 * 1024 * 1024;

export interface Uploaded extends FileMeta {
  id: string;
}

async function upload(file: File, signal?: AbortSignal): Promise<Uploaded> {
  if (file.size > MAX_SIZE) throw new ApiError(413, `${file.name}: 20MB 까지 올릴 수 있어요`);
  const body = new FormData();
  body.append('file', file, file.name);
  return api<Uploaded>('/api/files', { method: 'POST', body, signal });
}

/** 올리지 못한 것은 알리고 나머지를 돌려준다 */
export async function uploadAll(files: File[], signal?: AbortSignal): Promise<Uploaded[]> {
  const out: Uploaded[] = [];
  for (const f of files) {
    if (signal?.aborted) break;
    try {
      out.push(await upload(f, signal));
    } catch (e) {
      if (signal?.aborted) break;
      toast.show(e instanceof ApiError ? e.message : `${f.name}: 올리지 못했어요`);
    }
  }
  return out;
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
