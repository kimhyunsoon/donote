import type { CellValue, Doc, EventItem, FileMeta } from './doc';

interface Base {
  path: string;
  /** 화면이 보던 내용의 해시. 앞선 내 수정이 저장되면 그 결과로 바뀐다 */
  rev: string;
}

export type Edit = Base &
  (
    | { kind: 'checkbox'; line: number; checked: boolean }
    | { kind: 'cell'; rowId: string; key: string; value: CellValue | null; files?: Record<string, FileMeta> }
    | { kind: 'event'; eventId: string; key: 'done' | 'status'; value: boolean | string | null }
  );

const TASK = /^((?:[\s>]*(?:[-*+]|\d{1,9}[.)]))+\s+\[)[ xX](\].*)$/s;

/** 줄바꿈을 남긴 채 나눈다. 홀로 쓴 CR 도 줄바꿈으로 센다 */
export function linesOf(text: string): string[] {
  return text.match(/[^\r\n]*(?:\r\n|\r|\n|$)/g) ?? [];
}

function without<T extends object>(v: T, key: string): T {
  const { [key as keyof T]: _, ...rest } = v;
  return rest as T;
}

export function withEvent<T extends EventItem>(e: T, edit: Extract<Edit, { kind: 'event' }>): T {
  return edit.value === null ? without(e, edit.key) : { ...e, [edit.key]: edit.value };
}

/** 저장되기 전에 화면에 먼저 보일 모양. 화면에서 알 수 없으면 받은 문서를 그대로 돌려준다 */
export function applyEdit(doc: Doc, edit: Edit): Doc {
  if (edit.kind === 'checkbox' && doc.kind === 'md') {
    const lines = linesOf(doc.text);
    const line = lines[edit.line - 1];
    const m = line === undefined ? null : TASK.exec(line);
    if (!m) return doc;
    lines[edit.line - 1] = `${m[1]}${edit.checked ? 'x' : ' '}${m[2]}`;
    return { ...doc, text: lines.join('') };
  }
  if (edit.kind === 'cell' && doc.kind === 'table' && doc.data) {
    const rows = doc.data.rows.map((r) => {
      if (r.id !== edit.rowId) return r;
      return edit.value === null ? without(r, edit.key) : { ...r, [edit.key]: edit.value };
    });
    return { ...doc, files: { ...doc.files, ...edit.files }, data: { ...doc.data, rows } };
  }
  if (edit.kind === 'event' && doc.kind === 'cal' && doc.data) {
    const events = doc.data.events.map((e) => (e.id === edit.eventId ? withEvent(e, edit) : e));
    return { ...doc, data: { ...doc.data, events } };
  }
  return doc;
}
