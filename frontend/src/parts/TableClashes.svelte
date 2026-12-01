<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { kindOf, labelOf, money, own, type CellValue, type Column, type Row } from '../lib/page';
  import { plainCell } from '../lib/table-view';
  import { clashKey, type Clash } from '../lib/table-merge';
  import type { Editor } from '../stores/editor.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';

  let { editor, table }: { editor: Editor; table: string } = $props();

  const t = $derived(own(editor.tables, table));
  const list = $derived([...(editor.clashes.get(table)?.values() ?? [])]);

  const EMPTY = '비어 있어요';

  function show(c: Column, v: CellValue | undefined): string {
    if (c.t === 'check') return v === true ? '함' : '안 함';
    if (v === undefined) return EMPTY;
    if (c.t === 'money') return typeof v === 'number' ? money(v) : EMPTY;
    if (c.t === 'datetime') return typeof v === 'string' ? dateLabel(v) : EMPTY;
    if (c.t === 'kind') return kindOf(c, v)?.name ?? EMPTY;
    return plainCell(c, v, editor.page) || EMPTY;
  }

  const rowOf = (id: string): Row | undefined => t?.rows.find((r) => r.id === id);
  const colOf = (id: string): Column | undefined => t?.cols.find((c) => c.id === id);

  /** 행을 알아볼 글. 첫 내용 칸이고, 비었으면 몇 번째 행인지 */
  function nameOf(row: string): string {
    const name = t?.cols.find((c) => c.t === 'content');
    const r = rowOf(row);
    const text = name && r ? plainCell(name, own(r, name.id), editor.page).split('\n')[0] : '';
    return text || `${(t?.rows.findIndex((x) => x.id === row) ?? 0) + 1}번째 행`;
  }

  interface Shown {
    where: string;
    mine: string;
    saved: string | null;
    title?: string;
    gone?: string;
    keep?: string;
  }

  function describe(k: Clash): Shown | null {
    if (k.what === 'row') {
      const r = rowOf(k.row);
      const cells = (t?.cols ?? []).flatMap((c) => (r && own(r, c.id) !== undefined ? [`${labelOf(c)}: ${show(c, own(r, c.id))}`] : []));
      return { where: nameOf(k.row), mine: cells.join('\n') || EMPTY, saved: null, title: '다른 기기에서 이 행을 지웠어요', gone: '이 표에 없어요', keep: '내 행 남기기' };
    }
    const c = colOf(k.col);
    if (!c) return null;
    const name = labelOf(c);
    if (k.what === 'col') {
      const n = t?.rows.filter((r) => own(r, c.id) !== undefined).length ?? 0;
      return { where: name, mine: `칸 ${n}개`, saved: null, title: '다른 기기에서 이 열을 지웠어요', gone: '이 표에 없어요', keep: '내 열 남기기' };
    }
    if (k.what === 'alias') return { where: `${c.name} 열의 이름`, mine: name, saved: k.saved ?? c.name };
    if (k.what === 'kind') return { where: `${name} 열의 구분 이름`, mine: c.kinds?.find((x) => x.id === k.kind)?.name ?? '', saved: k.saved };
    const r = rowOf(k.row);
    return { where: `${nameOf(k.row)}, ${name}`, mine: show(c, r && own(r, c.id)), saved: show(c, k.saved) };
  }

</script>

{#each list as k (clashKey(k))}
  {@const s = describe(k)}
  {#if s}
    <div class="clash">
      <ConflictChoice mine={s.mine} saved={s.saved} savedAt={editor.page.at} where={s.where} title={s.title} gone={s.gone} keep={s.keep} onpick={(w) => editor.resolveClash(table, k, w)} />
    </div>
  {/if}
{/each}

<style>
  .clash { margin-bottom: 12px; font-size: var(--fs); }
</style>
