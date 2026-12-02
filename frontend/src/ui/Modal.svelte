<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import { leave } from '../lib/motion';
  import { pushModal, type Modal } from '../lib/modal';

  interface Props {
    label: string;
    onclosed: () => void;
    children: Snippet;
  }
  let { label, onclosed, children }: Props = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let modal: Modal | undefined;

  onMount(() => {
    dialog?.showModal();
    modal = pushModal(() => onclosed());
    return () => modal?.release();
  });

  export function close(): void {
    modal?.requestClose();
  }
</script>

<!-- 바깥을 누르면 닫힌다. 키보드는 Esc 가 맡는다 -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={dialog}
  aria-label={label}
  out:leave|global={{ by: 8, dim: true }}
  oncancel={(e) => {
    e.preventDefault();
    close();
  }}
  onclick={(e) => e.target === dialog && close()}
>
  <div class="body">{@render children()}</div>
</dialog>

<style>
  dialog { width: min(420px, calc(100vw - 32px)); max-height: calc(100dvh - 32px); padding: 0; border: 1px solid var(--line); border-radius: var(--r2); background: var(--raise); box-shadow: var(--shadow); animation: in var(--t) var(--ease); }
  dialog::backdrop { background: var(--dim); animation: dim var(--t) var(--ease); }
  .body { padding: 24px; }
  @keyframes in { from { opacity: 0; transform: translateY(8px); } }
  @keyframes dim { from { opacity: 0; } }
</style>
