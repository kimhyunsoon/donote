import { own, type Table } from '../lib/page';
import { childrenIn, childrenOf } from '../lib/table';
import { confirm } from '../stores/confirm.svelte';

/** 칸이 가진 페이지가 있는 행을 지워도 되는지. 지우면 그 페이지도 함께 지워진다 */
export async function mayRemoveRow(t: Table | undefined, row: string): Promise<boolean> {
  const r = t?.rows.find((x) => x.id === row);
  const n = r && t ? t.cols.flatMap((c) => childrenOf(own(r, c.id))).length : 0;
  return n === 0 || (await confirm.ask({ title: '이 행을 지울까요?', detail: `행의 칸에 있는 페이지 ${n}개가 함께 지워져요.`, action: '지우기', danger: true }));
}

/** 표나 열을 지울 때 함께 지워지는 칸의 페이지를 알리는 글 */
export function pagesNote(t: Table | undefined, col?: string): string {
  if (!t) return '';
  const n = col === undefined ? childrenIn(t).length : t.rows.flatMap((r) => childrenOf(own(r, col))).length;
  return n > 0 ? ` 칸에 있는 페이지 ${n}개도 함께 지워져요.` : '';
}
