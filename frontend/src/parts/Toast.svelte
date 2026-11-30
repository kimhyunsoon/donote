<script lang="ts">
  import { toast } from '../stores/toast.svelte';
</script>

<div class="area" role="status" aria-live="polite">
  {#if toast.message}<div class="toast">{toast.message}</div>{/if}
</div>

<style>
  .area {
    position: fixed;
    left: 0;
    right: 0;
    bottom: calc(132px + env(safe-area-inset-bottom));
    display: flex;
    justify-content: center;
    pointer-events: none;
    z-index: 1000;
  }
  .toast {
    background: var(--solid);
    color: var(--on-solid);
    padding: 11px 18px;
    border-radius: 10px;
    max-width: 86vw;
    font-weight: 600;
    animation: rise 0.2s ease-out;
  }
  @keyframes rise { from { opacity: 0; transform: translateY(10px); } }
</style>
