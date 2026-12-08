<script lang="ts">
  import { confirm } from '../stores/confirm.svelte';
  import ConfirmBody from './ConfirmBody.svelte';
  import Modal from './Modal.svelte';

  let modal: Modal | undefined = $state();
  let yes = false;
</script>

<!-- 닫기가 히스토리 한 칸을 되돌리므로 다 닫힌 뒤에 답을 준다 -->
{#if confirm.question}
  <Modal
    bind:this={modal}
    label={confirm.question.title}
    onclosed={() => {
      const answer = yes;
      yes = false;
      confirm.answer(answer);
    }}
  >
    <ConfirmBody
      question={confirm.question}
      onanswer={(v) => {
        yes = v;
        modal?.close();
      }}
    />
  </Modal>
{/if}
