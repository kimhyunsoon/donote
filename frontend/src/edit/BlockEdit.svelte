<script lang="ts">
  import { allowsBreaks, isWritten, plainOf } from '../lib/blocks';
  import type { Incoming } from '../lib/incoming';
  import type { Block, FileBlock, Page, Piece } from '../lib/page';
  import BlockView from '../parts/BlockView.svelte';
  import UploadRow from '../parts/UploadRow.svelte';
  import type { Conflict } from '../lib/merge';
  import type { Caret, Editor } from '../stores/editor.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';
  import type { Span } from './dom';
  import FileEdit from './FileEdit.svelte';
  import Line from './Line.svelte';
  import TableEdit from './TableEdit.svelte';

  interface Props {
    editor: Editor;
    page: Page;
    block: Block;
    number: number;
    conflict: Conflict | undefined;
    /** 지금 글을 쓰고 있는 블럭 */
    current: boolean;
    /** 여러 블럭을 고른 가운데 하나 */
    picked: boolean;
    /** 끌고 있는 블럭 */
    moving: boolean;
    onwrite: (c: Piece[]) => void;
    oncheck: () => void;
    onkey: (e: KeyboardEvent, at: Span) => void;
    onenter: (at: Span) => void;
    ontyped: (at: number) => void;
    onmoved: (at: number) => void;
    onpaste: (text: string, at: Span) => void;
    onfiles: (got: Incoming) => void;
    onshow: (as: FileBlock['as']) => void;
    onresize: (w: number) => void;
    onremove: () => void;
    onfocus: () => void;
    onblur: () => void;
    oncompose: (on: boolean) => void;
    /** 글 칸이 아닌 블럭과 손잡이에서 누른 키 */
    onblockkey: (e: KeyboardEvent, where: 'block' | 'grip') => void;
    ongrip: (e: PointerEvent) => void;
    /** 표에서 위나 아래 블럭으로. 0 은 이 블럭 */
    onleave: (by: -1 | 0 | 1) => void;
    /** 되돌리는 키면 true */
    onundo: (e: KeyboardEvent) => boolean;
    onresolve: (which: 'mine' | 'saved') => void;
  }
  let {
    editor, page, block, number, conflict, current, picked, moving, onwrite, oncheck, onkey, onenter, ontyped, onmoved, onpaste, onfiles, onshow, onresize, onremove, onfocus, onblur, oncompose, onblockkey, ongrip, onleave, onundo, onresolve,
  }: Props = $props();

  const NAMES: Record<Block['t'], string> = {
    text: '텍스트', heading: '제목', check: '체크박스', bullet: '리스트', number: '리스트', remind: '리마인더', page: '페이지', pageref: '페이지 참조', file: '파일', table: '표', upload: '올리는 중인 파일',
  };
  const TITLES = ['큰 제목', '중간 제목', '작은 제목'];

  let line: Line | undefined = $state();
  let table: TableEdit | undefined = $state();
  let root: HTMLElement | undefined = $state();
  let grip: HTMLElement | undefined = $state();

  const label = $derived(block.t === 'heading' ? (TITLES[block.level - 1] as string) : NAMES[block.t]);
  const hint = $derived(block.t === 'text' ? (current ? "글을 쓰거나 '/' 로 고르기" : '') : label);

  export function focus(at: number, cell?: Caret['cell']): void {
    if (line) line.focus(at);
    else if (cell && table) table.focusCell(cell.row, cell.col);
    else {
      root?.focus({ preventScroll: true });
      root?.scrollIntoView({ block: 'nearest' });
    }
  }

  /** 표 안으로 들어간다. 표가 아니면 false */
  export function enter(): boolean {
    table?.enter();
    return table !== undefined;
  }

  export function focusGrip(): void {
    grip?.focus();
  }

  export function element(): HTMLElement | undefined {
    return root;
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="blk {block.t}{block.t === 'heading' ? ` disp h${block.level}` : ''}"
  class:moving
  class:picked
  class:still={!isWritten(block)}
  class:thumbed={block.t === 'file' && block.as === 'thumb'}
  data-block={block.id}
  bind:this={root}
  role="group"
  tabindex={isWritten(block) ? undefined : -1}
  aria-label={label}
  onkeydown={(e) => {
    // 안의 버튼에 서서도 되돌릴 수 있다
    if (e.target === root || (!e.defaultPrevented && (e.ctrlKey || e.metaKey) && (e.target as Element).closest('button, a'))) onblockkey(e, 'block');
  }}
  onfocusin={(e) => (e.target === root || block.t === 'table') && onfocus()}
>
  <button
    type="button"
    class="grip"
    tabindex="-1"
    aria-label="블럭 메뉴"
    aria-haspopup="menu"
    bind:this={grip}
    onpointerdown={ongrip}
    onkeydown={(e) => onblockkey(e, 'grip')}
  ></button>
  {#if conflict}
    <ConflictChoice mine={plainOf(block) ?? ''} saved={plainOf(conflict.saved)} savedAt={page.at} onpick={onresolve} />
  {:else if isWritten(block)}
    <div class="row" class:off={block.t === 'check' && block.on}>
      {#if block.t === 'check'}<span class="mark"><CheckBox checked={block.on} label={block.on ? '함' : '안 함'} onchange={oncheck} /></span>
      {:else if block.t === 'bullet' || block.t === 'number'}<span class="num">{block.t === 'bullet' ? '-' : `${number}.`}</span>{/if}
      <div class="grow"><Line bind:this={line} {page} pieces={block.c} breaks={allowsBreaks(block.t)} {label} placeholder={hint} onchange={onwrite} {onkey} {onenter} {ontyped} {onmoved} {onpaste} {onfiles} {onfocus} {onblur} {oncompose} /></div>
    </div>
  {:else if block.t === 'file'}
    <FileEdit {page} {block} {onshow} {onresize} />
  {:else if block.t === 'upload'}
    <div class="up"><UploadRow up={block.up} {onremove} /></div>
  {:else if block.t === 'table'}
    <TableEdit bind:this={table} {editor} {block} {onleave} {onundo} />
  {:else}
    <BlockView {page} {block} {number} />
  {/if}
</div>

<style>
  .blk { border-radius: var(--rc); }
  .blk.still { padding: 0; }
  .blk.still > .grip { top: 9px; }
  .blk.table > .grip { top: 22px; }
  .blk.upload > .grip { top: calc(50% - 10px); }
  /* 높은 사진에서는 위쪽에 둔다 */
  .blk.file > .grip { top: min(50% - 10px, 16px); }
  .blk:focus { outline: none; }
  .blk.still:focus::before, .blk.picked::before { content: ''; position: absolute; inset: 0 -8px; border-radius: var(--r); background: var(--sel); z-index: -1; }
  /* 사진은 둘레의 선으로 보인다 */
  .blk.thumbed:not(.picked):focus::before { content: none; }
  .blk:focus-within { z-index: 1; }
  .h1 { margin-top: 26px; }
  .h2 { margin-top: 16px; }
  .h3 { margin-top: 10px; }
  .h1 > .grip { top: 13px; }
  .h2 > .grip { top: 10px; }
  .up { padding: 5px 0; }
  .moving { opacity: 0.4; }
  .row { display: flex; align-items: flex-start; gap: 10px; }
  .bullet .row, .number .row { gap: 8px; }
  .mark { display: grid; place-items: center; height: 1.65em; flex-shrink: 0; }
  .heading :global(.line) { min-height: 1.3em; }
  .grip { touch-action: none; cursor: grab; opacity: 0; transition: opacity 0.1s; }
  .blk:hover > .grip, .grip:focus-visible, .blk:focus-within > .grip { opacity: 1; }
  @media (hover: none) {
    .grip { opacity: 0.6; }
  }
</style>
