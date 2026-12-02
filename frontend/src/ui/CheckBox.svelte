<script lang="ts">
  interface Props {
    checked: boolean;
    label: string;
    disabled?: boolean;
    tabindex?: number;
    onchange?: (checked: boolean) => void;
  }
  let { checked, label, disabled = false, tabindex, onchange }: Props = $props();

  // 처음 그릴 때와 다른 곳에서 바뀐 것은 움직이지 않는다
  let pressed = $state(false);
</script>

<button type="button" role="checkbox" aria-checked={checked} aria-label={label} {disabled} {tabindex} onclick={() => {
    pressed = true;
    onchange?.(!checked);
  }}>
  <span class="box" class:on={checked} class:pressed></span>
</button>

<style>
  /* 보이는 칸보다 누르는 곳이 넓다. 글 사이에 놓여도 자리는 넓히지 않는다 */
  button { position: relative; width: 20px; height: 20px; flex-shrink: 0; border-radius: var(--rc); }
  button::before { content: ''; position: absolute; inset: calc((20px - var(--tap)) / 2); }
  .box { display: grid; place-items: center; width: 20px; height: 20px; border: 1.5px solid var(--sub); border-radius: var(--rc); transition: background-color var(--t-fast) var(--ease), border-color var(--t-fast) var(--ease), transform var(--t-fast) var(--ease); }
  button:active:enabled .box { transform: scale(0.9); }
  .on { background: var(--acc); border-color: transparent; }
  .on::after { content: ''; width: 5px; height: 10px; border: solid var(--on); border-width: 0 2px 2px 0; transform: translateY(-1px) rotate(45deg); }
  .pressed.on::after { animation: tick var(--t) var(--ease); }
  @keyframes tick { from { opacity: 0; transform: translateY(-1px) rotate(45deg) scale(0.4); } }
  button:disabled { opacity: 0.4; }
</style>
