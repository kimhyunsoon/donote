<script lang="ts">
  import type { FileMeta } from '../lib/doc';
  import { definitionsOf, parseMarkdown, type MdContext } from '../lib/markdown';
  import MdNode from './MdNode.svelte';

  interface Props {
    text: string;
    files: Record<string, FileMeta>;
    /** 없으면 할 일을 누를 수 없다 */
    check?: (line: number, checked: boolean) => void;
    /** 대화 칸처럼 좁은 자리에 보일 때 */
    compact?: boolean;
  }
  let { text, files, check, compact = false }: Props = $props();

  const root = $derived(parseMarkdown(text));
  const context = $derived<MdContext>({ definitions: definitionsOf(root), files, check });
  // 링크 정의는 화면에 그려지지 않는다
  const blocks = $derived(root.children.filter((n) => n.type !== 'definition'));

  let article: HTMLElement | undefined = $state();

  // 끌어다 놓을 자리를 줄 번호로 바꿀 수 있게 블록마다 끝 줄을 적는다
  $effect(() => {
    blocks.forEach((b, i) => {
      const el = article?.children[i];
      if (el instanceof HTMLElement) el.dataset.end = String(b.position?.end.line ?? '');
    });
  });
</script>

<article class:compact bind:this={article}>
  {#each blocks as node, i (i)}<MdNode {node} {context} />{/each}
</article>

<style>
  article { overflow-wrap: anywhere; line-height: 1.7; }
  article :global(> *) { max-width: 760px; margin-left: auto; margin-right: auto; }
  /* 표만 본문보다 넓게 쓴다 */
  article :global(> .table) { max-width: 1080px; }
  article :global(h1), article :global(h2), article :global(h3), article :global(h4), article :global(h5), article :global(h6) {
    line-height: 1.3;
    font-weight: 700;
    margin-top: 1.5em;
    margin-bottom: 0.5em;
  }
  article :global(> :first-child) { margin-top: 0; }
  article :global(h1) { font-size: 1.9rem; }
  article :global(h2) { font-size: 1.4rem; }
  article :global(h3) { font-size: 1.17rem; }
  article :global(h4), article :global(h5), article :global(h6) { font-size: 1rem; }
  article :global(p) { margin-top: 0.6em; margin-bottom: 0.6em; }
  article :global(ul), article :global(ol) { padding-left: 1.5em; margin-top: 0.4em; margin-bottom: 0.4em; }
  article :global(ul) { list-style: disc; }
  article :global(li) { margin: 0.2em 0; }
  article :global(li.task) { list-style: none; margin-left: -1.5em; display: flex; gap: 10px; }
  article :global(li.task > .box) { display: flex; align-items: center; height: 1.7em; }
  article :global(li.task > .rest) { flex: 1; min-width: 0; }
  article :global(li.task.done > .rest > .line) { color: var(--text-sub); text-decoration: line-through; }
  article :global(blockquote) { margin-top: 0.8em; margin-bottom: 0.8em; padding-left: 14px; border-left: 3px solid var(--text); }
  article :global(hr) { border: 0; border-top: 1px solid var(--border); margin-top: 1.6em; margin-bottom: 1.6em; }
  article :global(code) { font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 0.9em; background: var(--hover); border-radius: 4px; padding: 2px 5px; }
  article :global(pre) { background: var(--side); border-radius: 8px; padding: 14px 16px; overflow-x: auto; line-height: 1.55; }
  article :global(pre code) { background: none; padding: 0; }
  article :global(.raw) { white-space: pre-wrap; }
  article :global(> .raw), article :global(blockquote > .raw), article :global(li > .raw), article :global(.rest > .raw) { display: block; margin-top: 0.6em; margin-bottom: 0.6em; }
  article :global(.table) { width: fit-content; min-width: min(760px, 100%); max-width: 100%; overflow-x: auto; margin-top: 0.8em; margin-bottom: 0.8em; }
  article :global(table) { width: 100%; border-collapse: collapse; line-height: 1.5; }
  article :global(th), article :global(td) { border: 1px solid var(--border); padding: 7px 12px; text-align: left; min-width: 88px; overflow-wrap: normal; }
  article :global(th) { background: var(--side); font-weight: 600; }
  @media (pointer: coarse), (max-width: 1023.98px) {
    /* 이웃한 칸을 잘못 누르지 않게 줄을 벌린다 */
    article :global(li.task) { margin-top: 0; margin-bottom: 0; }
    article :global(li.task > .box) { height: 44px; }
    article :global(li.task > .rest) { padding-top: calc(22px - 0.85em); min-height: 44px; }
    article :global(li.task > .rest > ul), article :global(li.task > .rest > ol) { margin-top: calc(22px - 0.85em); }
  }
  article :global(.right) { text-align: right; }
  article :global(.center) { text-align: center; }
  /* 좁은 자리에서는 제목과 간격을 줄인다 */
  .compact { line-height: 1.6; }
  .compact :global(h1) { font-size: 1.2rem; }
  .compact :global(h2) { font-size: 1.1rem; }
  .compact :global(h3) { font-size: 1.03rem; }
  .compact :global(> :last-child) { margin-bottom: 0; }
  .compact :global(.table) { min-width: 0; margin-left: 0; }
  .compact :global(li.task) { margin-left: -1.5em; }
  .compact :global(li.task > .box) { height: 1.6em; }
  .compact :global(li.task > .rest) { padding-top: 0; min-height: 0; }
</style>
