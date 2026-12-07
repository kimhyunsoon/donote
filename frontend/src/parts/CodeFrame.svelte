<script lang="ts">
  import type { Snippet } from 'svelte';
  import { copyText, langLabel } from '../lib/code.svelte';
  import Icon from '../ui/Icon.svelte';

  interface Props {
    lang: string | undefined;
    /** 복사할 글 */
    text: string;
    /** 있으면 언어 이름을 눌러 고른다 */
    onpick?: (el: HTMLElement) => void;
    children: Snippet;
  }
  let { lang, text, onpick, children }: Props = $props();

  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function copy(): Promise<void> {
    if (!(await copyText(text))) return;
    copied = true;
    clearTimeout(timer);
    timer = setTimeout(() => (copied = false), 1500);
  }

  $effect(() => () => clearTimeout(timer));
</script>

<div class="codebox">
  <div class="band">
    {#if onpick}
      <button type="button" class="lang" aria-haspopup="menu" aria-label="언어 {langLabel(lang)} 바꾸기" onmousedown={(e) => e.preventDefault()} onclick={(e) => onpick(e.currentTarget)}>{langLabel(lang)}<Icon name="caret-down" size={12} /></button>
    {:else}
      <span class="lang">{langLabel(lang)}</span>
    {/if}
    <button type="button" class="copy" aria-label="코드 복사" onmousedown={(e) => e.preventDefault()} onclick={() => void copy()}>
      <Icon name={copied ? 'check' : 'copy'} size={15} /><span>{copied ? '복사했어요' : '복사'}</span>
    </button>
  </div>
  <!-- 가로로만 스크롤한다. 세로 손짓은 페이지가 받는다 -->
  <div class="scroll">{@render children()}</div>
</div>

<style>
  .codebox { border-radius: var(--r); background: var(--code-bg); }
  .band { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 4px 6px 0; color: var(--sub); font-size: var(--fs-tiny); }
  .lang, .copy { display: inline-flex; align-items: center; gap: 4px; min-height: 26px; padding: 0 6px; border-radius: var(--rc); transition: background var(--t-fast) var(--ease), color var(--t-fast) var(--ease); }
  .copy { opacity: 0; }
  .codebox:hover .copy, .copy:focus-visible { opacity: 1; }
  @media (hover: none) {
    .copy { opacity: 1; }
  }
  @media (hover: hover) {
    .lang:is(button):hover, .copy:hover { background: var(--sel); color: var(--ink); }
  }
  .scroll { overflow-x: auto; overflow-y: hidden; padding: 4px 14px 12px; font-family: var(--mono); font-size: var(--fs-code); line-height: 1.6; }
  .scroll :global(.hljs-keyword), .scroll :global(.hljs-selector-tag), .scroll :global(.hljs-built_in), .scroll :global(.hljs-literal) { color: var(--code-key); }
  .scroll :global(.hljs-string), .scroll :global(.hljs-regexp), .scroll :global(.hljs-addition), .scroll :global(.hljs-symbol) { color: var(--code-str); }
  .scroll :global(.hljs-number), .scroll :global(.hljs-variable), .scroll :global(.hljs-template-variable) { color: var(--code-num); }
  .scroll :global(.hljs-comment), .scroll :global(.hljs-quote), .scroll :global(.hljs-deletion) { color: var(--code-com); font-style: italic; }
  .scroll :global(.hljs-title), .scroll :global(.hljs-section), .scroll :global(.hljs-name) { color: var(--code-fn); }
  .scroll :global(.hljs-type), .scroll :global(.hljs-class), .scroll :global(.hljs-selector-class), .scroll :global(.hljs-selector-id) { color: var(--code-type); }
  .scroll :global(.hljs-attr), .scroll :global(.hljs-attribute), .scroll :global(.hljs-property) { color: var(--code-attr); }
  .scroll :global(.hljs-meta), .scroll :global(.hljs-doctag), .scroll :global(.hljs-tag) { color: var(--code-meta); }
  .scroll :global(.hljs-params) { color: inherit; }
  .scroll :global(.hljs-emphasis) { font-style: italic; }
  .scroll :global(.hljs-strong) { font-weight: 600; }
</style>
