<script lang="ts">
  import { library } from '../stores/library.svelte';
  import { chat } from '../stores/chat.svelte';
  import { prompt } from '../stores/prompt.svelte';
  import { labelOf } from '../lib/tree';
  import Icon from './Icon.svelte';

  interface Props {
    rows?: number;
    /** 보낸 뒤 한 번 */
    onsent?: () => void;
  }
  let { rows = 3, onsent }: Props = $props();
  let area: HTMLTextAreaElement | undefined = $state();

  const scopeLabel = $derived.by(() => {
    if (prompt.scopePath === null) return null;
    const node = library.find(prompt.scopePath);
    return node ? labelOf(node) : '선택한 문서';
  });
  const empty = $derived(prompt.draft.trim() === '');

  export function focus(): void {
    area?.focus();
  }

  async function send(): Promise<void> {
    if (await chat.send()) onsent?.();
  }

  function onkeydown(e: KeyboardEvent): void {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }
</script>

<div class="box">
  {#if scopeLabel !== null}
    <div class="scope">
      <span>{scopeLabel}</span>
      <button aria-label="대상 문서 떼기" onclick={() => (prompt.scopePath = null)}><Icon name="close" size={14} /></button>
    </div>
  {/if}
  <textarea
    bind:this={area}
    bind:value={prompt.draft}
    {rows}
    {onkeydown}
    placeholder="무엇을 할까요?"
    aria-label="요청"
  ></textarea>
  <div class="foot">
    <button class="send" aria-label="보내기" disabled={empty || chat.sending} onclick={() => void send()}><Icon name="send" /></button>
  </div>
</div>

<style>
  .box { border: 1px solid var(--border); border-radius: 12px; background: var(--bg); padding: 10px; }
  .box:focus-within { border-color: var(--text-sub); }
  .scope {
    display: inline-flex;
    align-items: center;
    max-width: 100%;
    background: var(--hover);
    border-radius: 8px;
    padding-left: 10px;
    margin-bottom: 6px;
    font-size: 0.87rem;
  }
  .scope span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .scope button { width: 44px; height: 44px; display: grid; place-items: center; flex-shrink: 0; }
  textarea {
    display: block;
    width: 100%;
    border: 0;
    padding: 2px 4px;
    background: none;
    resize: none;
    outline: none;
    line-height: 1.5;
  }
  textarea::placeholder { color: var(--text-sub); }
  .foot { display: flex; justify-content: flex-end; }
  .send {
    width: 44px;
    height: 44px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--solid);
    color: var(--on-solid);
  }
</style>
