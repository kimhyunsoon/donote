<script lang="ts">
  import { leave } from '../lib/motion';
  import { toast } from '../stores/toast.svelte';
  import ToastBody from './ToastBody.svelte';

  function run(): void {
    const action = toast.current?.action;
    toast.hide();
    action?.run();
  }
</script>

<div class="area" role="status" aria-live="polite">
  {#if toast.current}
    {#key toast.current}
      <div class="one" out:leave|global={{ by: 10 }}><ToastBody notice={toast.current} onaction={run} /></div>
    {/key}
  {/if}
</div>

<style>
  .area { position: fixed; left: 16px; right: 16px; bottom: calc(98px + env(safe-area-inset-bottom) + var(--cards, 0px)); transition: bottom var(--t) var(--ease); z-index: 80; display: flex; justify-content: center; pointer-events: none; }
  .one { min-width: min(320px, 100%); max-width: 560px; pointer-events: auto; animation: rise var(--t) var(--ease); }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
</style>
