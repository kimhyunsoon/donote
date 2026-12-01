<script lang="ts">
  import type { Question } from '../stores/confirm.svelte';
  import Button from './Button.svelte';

  interface Props {
    question: Question;
    onanswer: (yes: boolean) => void;
  }
  let { question, onanswer }: Props = $props();

  let row: HTMLElement | undefined = $state();

  function onkeydown(e: KeyboardEvent): void {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    row?.querySelectorAll('button')[e.key === 'ArrowLeft' ? 0 : 1]?.focus();
  }
</script>

<h3 class="disp">{question.title}</h3>
{#if question.detail}<p class="sub">{question.detail}</p>{/if}
<div class="row" role="presentation" bind:this={row} {onkeydown}>
  <Button onclick={() => onanswer(false)}>취소</Button>
  <Button variant={question.danger ? 'danger' : 'primary'} onclick={() => onanswer(true)}>{question.action}</Button>
</div>

<style>
  h3 { font-size: 22px; }
  p { margin-top: 6px; }
  .row { display: flex; justify-content: flex-end; gap: 10px; margin-top: 20px; }
</style>
