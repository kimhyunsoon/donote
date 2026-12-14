<script lang="ts">
  import { math } from '../lib/code.svelte';

  interface Props {
    /** LaTeX 원문 */
    text: string;
    /** 수식을 그렸는지. 아직 불러오는 중이거나 읽지 못한 수식이면 false */
    ok?: boolean;
    /** 수식을 누르면 */
    onclick?: () => void;
  }
  let { text, ok = $bindable(false), onclick }: Props = $props();

  let el: HTMLElement | undefined = $state();

  $effect(() => {
    if (!math.lib) return math.load();
    if (!el) return;
    if (text.trim() === '') {
      el.replaceChildren();
      ok = false;
    } else ok = math.draw(el, text);
  });
</script>

<!-- 키보드로는 원문 칸에 바로 들어간다. 누르기는 원문 칸으로 가는 지름길이다 -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="math" class:hide={!ok} class:press={onclick} bind:this={el} {onclick}></div>

<style>
  .math { padding: 2px 0; font-size: var(--fs); }
  .math.hide { display: none; }
  .press { cursor: text; }
  .math :global(.katex-display) { margin: 0; }
</style>
