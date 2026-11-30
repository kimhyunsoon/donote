<script lang="ts" module>
  /** 목록을 연 칸 */
  export interface MenuAt {
    row: string;
    key: string;
    anchor: HTMLElement;
  }
</script>

<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { cellOf, type CellValue, type Column, type Row, type TableDoc } from '../lib/doc';
  import { pickFiles } from '../lib/upload';
  import Choices from '../parts/Choices.svelte';
  import FileField from '../parts/FileField.svelte';
  import { uploadToCell } from '../stores/attach';
  import { edits } from '../stores/edits.svelte';

  interface Props {
    doc: TableDoc;
    row: Row;
    column: Column;
    at: MenuAt;
    onclosed: (at: MenuAt) => void;
  }
  let { doc, row, column, at, onclosed }: Props = $props();

  const GAP = 6;
  const EDGE = 8;

  // 다른 칸을 열어 이것이 사라진 뒤에도 닫힘 이벤트가 올 수 있다
  const opened = untrack(() => at);

  let panel: HTMLElement | undefined = $state();
  let top = $state(0);
  let left = $state(0);

  const value = $derived(cellOf(row, column.key));
  const list = $derived(Array.isArray(value) ? value : typeof value === 'string' ? [value] : []);

  // 표 안에서 잘리지 않게 맨 위에 띄우고, 화면을 벗어나면 안쪽으로 옮긴다
  async function open(): Promise<void> {
    panel?.showPopover();
    await tick();
    if (!panel) return;
    const a = opened.anchor.getBoundingClientRect();
    const { offsetWidth: w, offsetHeight: h } = panel;
    const below = a.bottom + GAP;
    top = below + h > window.innerHeight - EDGE ? Math.max(EDGE, a.top - GAP - h) : below;
    left = Math.max(EDGE, Math.min(a.left, window.innerWidth - EDGE - w));
    panel.querySelector<HTMLElement>('button')?.focus();
  }

  onMount(() => {
    void open();
    // 칸이 움직이면 떨어져 보이므로 닫는다. 열기 전에 끝난 스크롤의 이벤트가 늦게 오기도 한다
    const from = opened.anchor.getBoundingClientRect();
    const moved = (): void => {
      const now = opened.anchor.getBoundingClientRect();
      if (Math.abs(now.top - from.top) + Math.abs(now.left - from.left) > 2) close();
    };
    window.addEventListener('scroll', moved, true);
    window.addEventListener('resize', close);
    return () => {
      window.removeEventListener('scroll', moved, true);
      window.removeEventListener('resize', close);
    };
  });

  function close(): void {
    panel?.hidePopover();
  }

  function set(v: CellValue | null): void {
    edits.cell(doc, row.id, column.key, v);
  }

  async function attach(): Promise<void> {
    const [table, rowId, key] = [doc, row.id, column.key];
    await uploadToCell(table, rowId, key, await pickFiles());
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    close();
    opened.anchor.focus();
  }
</script>

<div
  class="menu"
  popover="auto"
  bind:this={panel}
  style:top="{top}px"
  style:left="{left}px"
  role="dialog"
  aria-label={column.label}
  tabindex="-1"
  ontoggle={(e) => e.newState === 'closed' && onclosed(opened)}
  {onkeydown}
>
  <p>{column.label}</p>
  {#if column.type === 'file'}
    <FileField value={list} files={doc.files} onset={set} onattach={() => void attach()} />
  {:else}
    <Choices
      label={column.label}
      options={column.options ?? []}
      value={list}
      multiple={column.type === 'multi'}
      onset={(v) => {
        set(v);
        if (column.type === 'select') close();
      }}
    />
  {/if}
</div>

<style>
  .menu {
    position: fixed;
    inset: auto;
    margin: 0;
    width: max-content;
    max-width: 300px;
    max-height: 60vh;
    overflow-y: auto;
    padding: 10px 12px 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg);
    color: var(--text);
    box-shadow: var(--shadow);
  }
  p { margin-bottom: 6px; font-size: 0.87rem; color: var(--text-sub); }
</style>
