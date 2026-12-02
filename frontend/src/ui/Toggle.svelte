<script lang="ts">
  interface Props {
    checked: boolean;
    label: string;
    disabled?: boolean;
    onchange?: (checked: boolean) => void;
  }
  let { checked, label, disabled = false, onchange }: Props = $props();
</script>

<button type="button" role="switch" aria-checked={checked} aria-label={label} {disabled} class:on={checked} onclick={() => onchange?.(!checked)}></button>

<style>
  button { position: relative; width: 40px; height: 24px; flex-shrink: 0; border-radius: 20px; background: var(--sub); transition: background-color var(--t) var(--ease); }
  button::before { content: ''; position: absolute; inset: calc((24px - var(--tap)) / 2) 0; }
  button::after { content: ''; position: absolute; left: 3px; top: 3px; width: 18px; height: 18px; border-radius: 50%; background: var(--bg); transition: transform var(--t) var(--ease), background-color var(--t) var(--ease); }
  .on { background: var(--acc); }
  .on::after { background: var(--on); transform: translateX(16px); }
  button:disabled { opacity: 0.4; }
</style>
