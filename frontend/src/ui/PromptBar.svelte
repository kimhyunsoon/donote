<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    ready: boolean;
    onsend: () => void;
    /** 글을 쓰는 칸 */
    children: Snippet;
  }
  let { ready, onsend, children }: Props = $props();
</script>

<div class="ask" data-anchor>
  <div class="field">{@render children()}</div>
  <button type="button" aria-label="보내기" disabled={!ready} onclick={onsend}></button>
</div>

<style>
  .ask { display: flex; align-items: flex-end; gap: 10px; min-height: 54px; padding: 6px 6px 6px 20px; border: 1px solid var(--line); border-radius: var(--rask); background: var(--raise); box-shadow: var(--shadow); transition: border-color var(--t-fast) var(--ease); }
  .field { flex: 1; min-width: 0; max-height: 160px; padding: 7px 0; overflow-y: auto; font-size: 16px; line-height: 26px; }
  .ask:focus-within { border-color: var(--focus); }
  button { display: grid; place-items: center; width: 40px; height: 40px; flex-shrink: 0; border-radius: 50%; background: var(--acc); transition: opacity var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  button:disabled { opacity: 0.35; }
  button:active:enabled { transform: scale(0.92); }
  button::after { content: ''; width: 9px; height: 9px; border: solid var(--on); border-width: 2px 2px 0 0; transform: translateY(2px) rotate(-45deg); }
</style>
