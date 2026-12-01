<script lang="ts">
  interface Props {
    value: string;
    placeholder: string;
    disabled?: boolean;
    onsend: (text: string) => void;
  }
  let { value = $bindable(), placeholder, disabled = false, onsend }: Props = $props();

  const ready = $derived(!disabled && value.trim() !== '');

  function grow(node: HTMLTextAreaElement): void {
    node.style.height = 'auto';
    node.style.height = `${Math.min(node.scrollHeight, 160)}px`;
  }
</script>

<form
  class="ask"
  onsubmit={(e) => {
    e.preventDefault();
    if (ready) onsend(value);
  }}
>
  <textarea bind:value rows="1" {placeholder} aria-label={placeholder} {disabled} oninput={(e) => grow(e.currentTarget)}></textarea>
  <button type="submit" aria-label="보내기" disabled={!ready}></button>
</form>

<style>
  .ask { display: flex; align-items: flex-end; gap: 10px; min-height: 54px; padding: 6px 6px 6px 20px; border: 1px solid var(--line); border-radius: var(--rask); background: var(--raise); box-shadow: var(--shadow); }
  textarea { flex: 1; min-width: 0; min-height: 40px; max-height: 160px; padding: 7px 0; border: 0; background: none; outline: none; resize: none; line-height: 26px; }
  .ask:focus-within { border-color: var(--ink); }
  button { display: grid; place-items: center; width: 40px; height: 40px; flex-shrink: 0; border-radius: 50%; background: var(--acc); }
  button::after { content: ''; width: 9px; height: 9px; border: solid var(--on); border-width: 2px 2px 0 0; transform: translateY(2px) rotate(-45deg); }
</style>
