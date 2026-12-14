<script lang="ts">
  import { untrack } from 'svelte';
  import type { MenuItem } from '../lib/menu';
  import { dateLabel } from '../lib/dates';
  import { labelOf, money, numberOf, own, type Column } from '../lib/page';
  import { opLabel, rangeLabel, rangeOf, rangeOps, valuesOf, type Range, type RangeOp, type TableLook } from '../lib/table-view';
  import { tableLooks } from '../stores/table-looks.svelte';
  import Button from '../ui/Button.svelte';
  import Menu from '../ui/Menu.svelte';
  import MonthPicker from '../ui/MonthPicker.svelte';
  import Segmented from '../ui/Segmented.svelte';

  interface Props {
    table: string;
    /** 숫자나 일시 열 */
    col: Column;
    look: TableLook;
    onclose: () => void;
  }
  let { table, col, look, onclose }: Props = $props();

  const ALL = 'all';
  const dated = $derived(col.t === 'datetime');

  /** 걸려 있는 조건. 값을 다 넣지 않았으면 null */
  const active = $derived(rangeOf(col, look));
  /** 넣던 조건. 값을 다 넣지 않았어도 있다 */
  const saved = $derived(own(look.ranges, col.id));

  /** 값을 넣는 조건을 고르면 값 넣는 칸으로 넘어간다 */
  let editing = $state<RangeOp | null>(untrack(() => (saved && valuesOf(saved.op) > 0 && !rangeOf(col, look) ? saved.op : null)));
  /** 기간에서 지금 고르는 쪽 */
  let side = $state<'a' | 'b'>('a');

  const items = $derived<MenuItem[]>([
    { id: ALL, label: '모두 보기', checked: active === null },
    ...rangeOps(col).map((op) => ({
      id: `=${op}`,
      label: opLabel(col, op),
      checked: active?.op === op,
      end: active?.op === op && valuesOf(op) > 0 ? rangeLabel(col, active) : undefined,
    })),
  ]);

  function save(range: Range | null): void {
    tableLooks.setRange(table, col.id, range);
  }

  function pick(id: string): void {
    if (id === ALL) {
      save(null);
      return;
    }
    const op = id.slice(1) as RangeOp;
    if (valuesOf(op) === 0) {
      save({ op });
      return;
    }
    // 같은 수의 값을 받는 조건으로 바꾸면 넣은 값을 이어 쓴다
    const keep = saved && valuesOf(saved.op) === valuesOf(op) ? { a: saved.a, b: saved.b } : saved && valuesOf(saved.op) > 0 ? { a: saved.a } : {};
    save({ op, ...keep });
    side = 'a';
    editing = op;
    numbers = [text(keep.a), text(keep.b)];
  }

  function text(v: number | string | undefined): string {
    return typeof v === 'number' ? String(v) : '';
  }

  // 숫자 조건의 값

  let numbers = $state<[string, string]>(untrack(() => [text(saved?.a), text(saved?.b)]));

  function typed(i: 0 | 1): void {
    if (!editing) return;
    numbers[i] = numbers[i].replace(/[^\d,.-]/g, '');
    const n = numberOf(numbers[i]);
    const now = own(look.ranges, col.id) ?? { op: editing };
    save({ ...now, op: editing, [i === 0 ? 'a' : 'b']: n });
  }

  // 날짜 조건의 값

  function day(d: string): void {
    if (!editing) return;
    const now = own(look.ranges, col.id) ?? { op: editing };
    save({ ...now, op: editing, [side]: d });
    if (valuesOf(editing) === 2 && side === 'a') side = 'b';
  }

  const shownDay = $derived(saved && typeof saved[side] === 'string' ? (saved[side] as string) : '');
  const summary = $derived(active ? rangeLabel(col, active) : '값을 넣으면 걸려요');

  function sideLabel(v: number | string | undefined, empty: string): string {
    return typeof v === 'string' ? dateLabel(v) : typeof v === 'number' ? money(v) : empty;
  }
</script>

{#if editing}
  <div class="value">
    <div class="head">
      <Button small variant="ghost" icon="caret-left" aria-label="조건 고르기" onclick={() => (editing = null)} />
      <b class="grow">{labelOf(col)} {opLabel(col, editing)}</b>
    </div>
    {#if dated}
      {#if valuesOf(editing) === 2}
        <div class="sides">
          <Segmented
            label="고를 날"
            options={[
              { value: 'a', label: sideLabel(saved?.a, '시작') },
              { value: 'b', label: sideLabel(saved?.b, '끝') },
            ]}
            value={side}
            onchange={(v) => (side = v)}
          />
        </div>
      {/if}
      <MonthPicker value={shownDay} onpick={day} />
    {:else}
      <div class="nums">
        <!-- svelte-ignore a11y_autofocus -->
        <input class="num" inputmode="decimal" autofocus placeholder={valuesOf(editing) === 2 ? '부터' : '값'} aria-label={valuesOf(editing) === 2 ? '시작 값' : '값'} bind:value={numbers[0]} oninput={() => typed(0)} onkeydown={(e) => e.key === 'Enter' && !e.isComposing && onclose()} />
        {#if valuesOf(editing) === 2}
          <span class="sub">~</span>
          <input class="num" inputmode="decimal" placeholder="까지" aria-label="끝 값" bind:value={numbers[1]} oninput={() => typed(1)} onkeydown={(e) => e.key === 'Enter' && !e.isComposing && onclose()} />
        {/if}
      </div>
    {/if}
    <div class="foot">
      <span class="grow num" class:sub={!active}>{summary}</span>
      <Button small variant="ghost" onclick={() => save(null)}>지우기</Button>
    </div>
  </div>
{:else}
  <Menu label="{labelOf(col)} 필터" focus {items} onpick={pick} {onclose} />
{/if}

<style>
  .head { display: flex; align-items: center; gap: 4px; margin-bottom: 6px; font-size: var(--fs-menu); }
  b { font-weight: 600; }
  .sides { margin-bottom: 8px; }
  .nums { display: flex; align-items: center; gap: 8px; padding: 0 4px 4px; }
  input { flex: 1; min-width: 0; height: 40px; padding: 0 12px; border: 1px solid var(--line); border-radius: var(--r); background: none; outline: none; text-align: right; font-size: var(--fs-menu); }
  input:focus { border-color: var(--focus); }
  .foot { display: flex; align-items: center; gap: 6px; padding: 8px 2px 0 10px; margin-top: 6px; border-top: 1px solid var(--line); font-size: var(--fs-menu); }
  @media (pointer: coarse) {
    input { font-size: 16px; }
  }
</style>
