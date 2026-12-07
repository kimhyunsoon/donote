<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { allowsBreaks, isEmpty, isWritten, plainOf } from '../lib/blocks';
  import { langLabel, langs, PLAIN } from '../lib/code.svelte';
  import { dateLabel } from '../lib/dates';
  import type { Incoming } from '../lib/incoming';
  import { noteOf } from '../lib/job';
  import { bulletShape } from '../lib/outline';
  import type { Block, FileBlock, Page, Piece } from '../lib/page';
  import BlockView from '../parts/BlockView.svelte';
  import Pieces from '../parts/Pieces.svelte';
  import UploadRow from '../parts/UploadRow.svelte';
  import type { Conflict } from '../lib/merge';
  import { claude } from '../stores/claude.svelte';
  import type { Caret, Editor } from '../stores/editor.svelte';
  import { textOf } from '../lib/pieces';
  import CodeFrame from '../parts/CodeFrame.svelte';
  import { lit } from '../stores/lit.svelte';
  import { requests } from '../stores/requests.svelte';
  import { viewport } from '../stores/viewport.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Popover from '../ui/Popover.svelte';
  import RequestBox from '../ui/RequestBox.svelte';
  import type { Span } from './dom';
  import Fold from '../parts/Fold.svelte';
  import FileEdit from './FileEdit.svelte';
  import Line from './Line.svelte';
  import TableEdit from './TableEdit.svelte';

  interface Props {
    editor: Editor;
    page: Page;
    block: Block;
    /** 보이는 들여쓰기 단계 */
    depth: number;
    /** 번호 리스트의 표시 */
    marker: string;
    /** 펼친 토글인지 */
    open: boolean;
    /** 펼친 토글의 안쪽이 비었는지 */
    hollow: boolean;
    conflict: Conflict | undefined;
    /** 지금 글을 쓰고 있는 블럭 */
    current: boolean;
    /** 여러 블럭을 고른 가운데 하나 */
    picked: boolean;
    /** 끌고 있는 블럭 */
    moving: boolean;
    /** 손가락으로 들어 올린 블럭 */
    lifted?: boolean;
    onwrite: (c: Piece[]) => void;
    oncheck: () => void;
    onkey: (e: KeyboardEvent, at: Span) => void;
    onenter: (at: Span) => void;
    ontyped: (at: number) => void;
    onmoved: (at: number) => void;
    onpaste: (text: string, at: Span, html: string) => void;
    onfiles: (got: Incoming) => void;
    onshow: (as: FileBlock['as']) => void;
    onresize: (w: number) => void;
    /** 모바일에서 크기를 고치는 사진 */
    sizing?: boolean;
    onsized?: () => void;
    onremove: () => void;
    onfocus: () => void;
    onblur: () => void;
    oncompose: (on: boolean) => void;
    /** 리마인더를 눌렀다. at 이 null 이면 블럭의 것 */
    onremind: (at: number | null, el: HTMLElement) => void;
    /** 이 글을 요청한다 */
    onask: () => void;
    /** 글 칸이 아닌 블럭과 손잡이에서 누른 키 */
    onblockkey: (e: KeyboardEvent, where: 'block' | 'grip') => void;
    ongrip: (e: PointerEvent) => void;
    /** 표에서 위나 아래 블럭으로. 0 은 이 블럭 */
    onleave: (by: -1 | 0 | 1) => void;
    /** 되돌리는 키면 true */
    onundo: (e: KeyboardEvent) => boolean;
    onresolve: (which: 'mine' | 'saved') => void;
    /** 들여쓰기(1)와 내어쓰기(-1) */
    ontab: (by: -1 | 1) => void;
    /** 토글을 접거나 편다 */
    onfold: () => void;
    /** 빈 토글의 안쪽에 쓴다 */
    oninside: () => void;
    /** 코드의 언어를 바꾼다. undefined 면 언어가 없다 */
    onlang: (lang: string | undefined) => void;
    /** 코드에서 Shift+Enter */
    onbreak: () => void;
  }
  let {
    editor, page, block, depth, marker, open, hollow, conflict, current, picked, moving, lifted = false, onwrite, oncheck, onkey, onenter, ontyped, onmoved, onpaste, onfiles, onshow, onresize, sizing = false, onsized = () => {}, onremove, onfocus, onblur, oncompose, onremind, onask, onblockkey, ongrip, onleave, onundo, onresolve, ontab, onfold, oninside, onlang, onbreak,
  }: Props = $props();

  const NAMES: Record<Block['t'], string> = {
    text: '텍스트', code: '코드', heading: '제목', check: '체크박스', bullet: '리스트', number: '리스트', toggle: '토글', remind: '리마인더', page: '페이지', pageref: '페이지 참조', file: '파일', table: '표', upload: '올리는 중인 파일',
  };
  const TITLES = ['큰 제목', '중간 제목', '작은 제목'];

  let line: Line | undefined = $state();
  let table: TableEdit | undefined = $state();
  let root: HTMLElement | undefined = $state();
  let grip: HTMLElement | undefined = $state();
  /** 언어를 고르는 메뉴가 붙은 단추 */
  let picker = $state<HTMLElement | null>(null);

  const langItems = $derived.by(() => {
    if (block.t !== 'code') return [];
    const lang = block.lang;
    const known = langs().includes(lang ?? '');
    return [{ id: '', label: PLAIN, checked: !known }, ...langs().map((l) => ({ id: l, label: langLabel(l), checked: l === lang }))];
  });

  const label = $derived(block.t === 'heading' ? (TITLES[block.level - 1] as string) : NAMES[block.t]);
  const hint = $derived(block.t === 'text' ? (current ? "글을 쓰거나 '/' 로 고르기" : '') : block.t === 'remind' ? '알릴 내용' : label);

  // 처리하는 동안에는 글 대신 진행을 보인다
  const job = $derived(requests.of(block.id));
  const asking = $derived(requests.busy(block.id));
  const writable = $derived(isWritten(block) && !asking);
  // 모바일은 블럭 메뉴에서 요청한다
  const askable = $derived(viewport.desktop && !claude.blocked && current && !asking && !conflict && block.t === 'text' && !isEmpty(block));

  // 글이 돌아오면 이어서 쓸 수 있게 한다
  let was = false;
  $effect.pre(() => {
    const on = asking;
    untrack(() => {
      if (was && !on && document.activeElement === root) void tick().then(() => line?.focus(-1));
      was = on;
    });
  });

  function cancelKey(e: KeyboardEvent): boolean {
    if (!job || e.isComposing) return false;
    const copy = (e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c' && getSelection()?.isCollapsed !== false;
    if (e.key !== 'Escape' && !copy) return false;
    e.preventDefault();
    e.stopPropagation();
    void requests.cancel(job.id);
    return true;
  }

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

  /** 본문의 Tab 은 들여쓰기라 블럭 안의 링크와 버튼은 Tab 순서에 넣지 않는다. 뜬 창과 고르는 상자, 표는 그대로 둔다 */
  function quiet(node: HTMLElement): { destroy: () => void } {
    const run = (): void => {
      if (node.classList.contains('table')) return;
      for (const el of node.querySelectorAll<HTMLElement>('a[href], button')) if (el.tabIndex >= 0 && !el.closest('section, .pop')) el.tabIndex = -1;
    };
    run();
    const watch = new MutationObserver(run);
    watch.observe(node, { childList: true, subtree: true });
    return { destroy: () => watch.disconnect() };
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="blk {block.t}{block.t === 'heading' ? ` disp h${block.level}` : ''} in{depth}"
  class:moving
  class:lifted
  class:picked
  class:current
  class:lit={lit.blocks.has(block.id)}
  class:still={!writable}
  class:asking
  class:thumbed={block.t === 'file' && block.as === 'thumb'}
  data-block={block.id}
  bind:this={root}
  use:quiet
  role="group"
  tabindex={writable ? undefined : -1}
  aria-label={label}
  onkeydown={(e) => {
    if (cancelKey(e)) return;
    // 글 칸과 표의 칸은 Tab 을 먼저 쓴다. 블럭 안에 뜬 창과 입력 칸, 고르는 상자에서는 초점을 옮긴다
    const inner = (e.target as Element).closest('.pop, dialog, input, textarea, select, section');
    if (e.key === 'Tab' && !inner && !conflict && !e.defaultPrevented && !e.ctrlKey && !e.altKey && !e.metaKey && !e.isComposing) {
      e.preventDefault();
      ontab(e.shiftKey ? -1 : 1);
      return;
    }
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
    oncontextmenu={(e) => e.preventDefault()}
    onkeydown={(e) => onblockkey(e, 'grip')}
  ></button>
  {#if conflict}
    <ConflictChoice mine={plainOf(block) ?? ''} saved={plainOf(conflict.saved)} savedAt={page.at} onpick={onresolve} />
  {:else if block.t === 'code'}
    <CodeFrame lang={block.lang} text={textOf(block.c)} onpick={(el) => (picker = picker === el ? null : el)}>
      <Line bind:this={line} {page} pieces={block.c} breaks code lang={block.lang} links={false} {label} placeholder={current ? '코드' : ''} onchange={onwrite} {onkey} {onenter} {ontyped} {onmoved} {onfocus} {onblur} {oncompose} {ontab} onbreak={onbreak} />
    </CodeFrame>
    {#if picker}
      <Popover label="언어" anchor={picker} width={220} onclose={() => (picker = null)}>
        <Menu label="언어" items={langItems} focus onpick={(id) => {
          picker = null;
          onlang(id === '' ? undefined : id);
        }} onclose={() => (picker = null)} />
      </Popover>
    {/if}
  {:else if isWritten(block) && asking}
    <RequestBox note={job ? noteOf(job) : '보내는 중'} value={null} stopping={!job || requests.stopping(job.id)} oncancel={() => job && void requests.cancel(job.id)}><Pieces {page} pieces={block.c} /></RequestBox>
  {:else if isWritten(block)}
    {#if askable}
      <button type="button" class="ask" tabindex="-1" aria-label="AI 에게 요청" title="AI 에게 요청 (Ctrl Enter)" onmousedown={(e) => e.preventDefault()} onclick={onask}><Icon name="sparkle" size={18} /></button>
    {/if}
    <div class="row" class:off={block.t === 'check' && block.on}>
      {#if block.t === 'check'}<span class="mark"><CheckBox checked={block.on} label={block.on ? '함' : '안 함'} tabindex={-1} onchange={oncheck} /></span>
      {:else if block.t === 'bullet'}<span class="mark dot s{bulletShape(marker)}"></span>
      {:else if block.t === 'number'}<span class="num mk">{marker}</span>
      {:else if block.t === 'toggle'}<span class="mark"><Fold {open} onclick={onfold} /></span>{/if}
      {#if block.t === 'remind'}
        <span class="mark"><Icon name="bell-ringing" /></span>
        <button type="button" class="when num" tabindex="-1" aria-haspopup="menu" aria-label="{dateLabel(block.at)} 리마인더 바꾸기" onclick={(e) => onremind(null, e.currentTarget)}>{dateLabel(block.at)}</button>
      {/if}
      <div class="grow"><Line bind:this={line} {page} pieces={block.c} breaks={allowsBreaks(block.t)} {label} placeholder={hint} onchange={onwrite} {onkey} {onenter} {ontyped} {onmoved} {onpaste} {onfiles} {onfocus} {onblur} {oncompose} {ontab} onremind={(at, _, el) => onremind(at, el)} /></div>
    </div>
    {#if block.t === 'toggle' && open && hollow}
      <button type="button" class="inside" tabindex="-1" onmousedown={(e) => e.preventDefault()} onclick={oninside}>비어 있어요. 눌러서 안에 쓰기</button>
    {/if}
  {:else if block.t === 'file'}
    <FileEdit {page} {block} {onshow} {onresize} {sizing} {onsized} />
  {:else if block.t === 'upload'}
    <div class="up"><UploadRow up={block.up} {onremove} /></div>
  {:else if block.t === 'table'}
    <TableEdit bind:this={table} {editor} {block} {onleave} {onundo} />
  {:else}
    <BlockView {page} {block} depth={0} {marker} />
  {/if}
</div>

<style>
  .blk { border-radius: var(--rc); }
  .blk.still { padding: 0; }
  .blk.still > .grip { top: 9px; }
  .blk.table > .grip { top: 22px; }
  .blk.upload > .grip { top: calc(50% - 10px); }
  .blk.code > .grip { top: 12px; }
  /* 높은 사진에서는 위쪽에 둔다 */
  .blk.file > .grip { top: min(50% - 10px, 16px); }
  .blk.asking { padding: 5px 0; }
  .blk.asking > .grip { top: 22px; }
  .blk.still.asking:focus-visible::before { content: none; }
  .ask { position: absolute; right: -46px; top: 2px; display: grid; place-items: center; width: 32px; height: 32px; border: 1px solid var(--line); border-radius: 50%; background: var(--raise); color: var(--ink); box-shadow: 0 2px 8px rgba(0, 0, 0, 0.08); animation: ask var(--t) var(--ease); transition: background var(--t-fast) var(--ease), color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  .ask::before { content: ''; position: absolute; inset: -5px; }
  .ask:active { transform: scale(0.9); }
  @keyframes ask { from { opacity: 0; transform: translateX(-6px); } }
  @media (hover: hover) {
    .ask:hover { background: var(--acc); color: var(--on); border-color: transparent; }
  }
  .blk:focus { outline: none; }
  .blk.picked::before { content: ''; position: absolute; inset: 0 -8px; border-radius: var(--r); background: var(--sel); z-index: -1; }
  /* 글 칸이 없는 블럭에 키보드로 들어오면 얇은 테두리로 보인다. 누른 초점은 표시하지 않는다 */
  .blk.still:not(.picked):focus-visible::before { content: ''; position: absolute; inset: 0 -8px; border: 1px solid var(--focus); border-radius: var(--r); pointer-events: none; }
  /* 사진은 둘레의 선으로 보인다 */
  .blk.thumbed:not(.picked):focus-visible::before { content: none; }
  @media (pointer: coarse) {
    .blk.still:not(.picked):focus-visible::before { content: none; }
  }
  .blk:focus-within { z-index: 1; }
  .h1 { margin-top: 26px; }
  .h2 { margin-top: 16px; }
  .h3 { margin-top: 10px; }
  .h1 > .grip { top: 13px; }
  .h2 > .grip { top: 10px; }
  .up { padding: 5px 0; }
  .moving { opacity: 0.4; transition: opacity var(--t-fast) var(--ease); }
  /* 길게 눌러 든 블럭은 살짝 떠오른다 */
  .moving.lifted { opacity: 0.7; transform: translateY(-2px); transition: opacity var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  .moving.lifted::before { content: ''; position: absolute; inset: 0 -8px; z-index: -1; border-radius: var(--r); background: var(--raise); box-shadow: var(--shadow); }
  .row { display: flex; align-items: flex-start; gap: 10px; transition: color var(--t) var(--ease); }
  .bullet .row, .number .row { gap: 8px; }
  /* 토글의 제목이 안쪽 블럭과 같은 자리에서 시작한다 */
  .toggle .row { gap: calc(var(--indent) - 22px); }
  .inside { display: block; margin: 2px 0 2px calc(var(--indent) - 6px); padding: 2px 6px; border-radius: var(--rc); color: var(--sub); font-size: var(--fs-small); transition: background var(--t-fast) var(--ease); }
  @media (hover: hover) {
    .inside:hover { background: var(--sel); }
  }
  .when { flex-shrink: 0; min-height: 1.65em; margin: 0 -6px; padding: 0 6px; border-radius: var(--rc); transition: background var(--t-fast) var(--ease); }
  .remind :global(.line) { color: var(--sub); }
  @media (hover: hover) {
    .when:hover { background: var(--sel); }
  }
  .mark { display: grid; place-items: center; height: 1.65em; flex-shrink: 0; }
  .heading :global(.line) { min-height: 1.3em; }
  .grip { touch-action: none; -webkit-touch-callout: none; cursor: grab; opacity: 0; transition: opacity var(--t-fast) var(--ease); }
  .blk:hover > .grip, .grip:focus-visible, .blk:focus-within > .grip { opacity: 1; }
  @media (hover: none) {
    .grip { opacity: 0.6; }
  }
  /* 모바일 터치에서는 쓰는 블럭에만 보인다 */
  @media (hover: none) and (max-width: 1023.98px) {
    .blk:not(.current):not(.picked):not(:focus-within) > .grip { opacity: 0; pointer-events: none; }
  }
  /* 좁은 화면은 여백이 좁아 손잡이를 여백 안에 둔다 */
  @media (max-width: 1023.98px) {
    .grip { left: -20px; }
    .grip::after { inset: -12px -8px; }
  }
</style>
