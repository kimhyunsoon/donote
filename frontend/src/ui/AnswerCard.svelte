<script lang="ts">
  import Button from './Button.svelte';
  import Emoji from './Emoji.svelte';

  interface Props {
    question: string;
    answer: string;
    /** 답변이 가리키는 페이지 */
    pages?: readonly { label: string; href: string; emoji: string | null }[];
    /** 없으면 이어서 요청할 수 없다 */
    onfollow?: () => void;
    onclose: () => void;
  }
  let { question, answer, pages = [], onfollow, onclose }: Props = $props();

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'Escape' || e.isComposing) return;
    e.preventDefault();
    e.stopPropagation();
    onclose();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="pop" aria-label="답변" {onkeydown}>
  <div class="head">
    <p class="q grow">{question}</p>
    <Button small variant="ghost" icon="x" aria-label="닫기" onclick={onclose} />
  </div>
  <div class="answer">{answer}</div>
  {#if pages.length > 0}
    <div class="pages">
      {#each pages as p (p.href)}<a class="chip" href={p.href}><Emoji of={p.emoji} size={16} />{p.label}</a>{/each}
    </div>
  {/if}
  {#if onfollow}<div class="foot"><Button onclick={onfollow}>이어서 요청</Button></div>{/if}
</section>

<style>
  .pop { padding: 16px 20px; }
  .head { display: flex; align-items: flex-start; gap: 8px; }
  .head :global(button) { margin: -4px -8px 0 0; }
  .q { font-size: var(--fs-small); color: var(--sub); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; overflow-wrap: anywhere; }
  .answer { max-height: 40vh; margin-top: 8px; overflow-y: auto; white-space: pre-wrap; overflow-wrap: anywhere; }
  .pages { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px; }
  .pages .chip { padding: 3px 10px; font-size: var(--fs-small); transition: background var(--t-fast) var(--ease); }
  .foot { display: flex; justify-content: flex-end; margin-top: 14px; }
  @media (hover: hover) {
    .pages .chip:hover { background: var(--sel); }
  }
  @media (pointer: coarse) {
    .pages .chip { min-height: 44px; }
  }
</style>
