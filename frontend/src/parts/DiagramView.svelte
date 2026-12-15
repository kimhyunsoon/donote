<script lang="ts">
  import { applySvgStyles, diagram } from '../lib/code.svelte';

  interface Props {
    /** mermaid 원문 */
    text: string;
    /** 그림을 그렸는지. 아직 불러오는 중이거나 읽지 못한 코드이면 false */
    ok?: boolean;
    /** 그림을 누르면 */
    onclick?: () => void;
  }
  let { text, ok = $bindable(false), onclick }: Props = $props();

  let el: HTMLElement | undefined = $state();
  let root: ShadowRoot | null = null;
  /** 이미 그린 그림이 있으면 고치는 동안 잠깐 기다렸다 다시 그린다 */
  let first = true;

  $effect(() => {
    if (!diagram.lib) return diagram.load();
    if (!el) return;
    const src = text;
    void diagram.dark;
    if (src.trim() === '') {
      root?.replaceChildren();
      ok = false;
      return;
    }
    let live = true;
    const timer = setTimeout(
      () => {
        void diagram.draw(src).then((svg) => {
          if (!live || !el) return;
          first = false;
          if (!svg) {
            ok = false;
            return;
          }
          root ??= el.attachShadow({ mode: 'open' });
          root.replaceChildren(svg);
          applySvgStyles(root, svg);
          ok = true;
        });
      },
      first ? 0 : 400,
    );
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });
</script>

<!-- 키보드로는 원문 칸에 바로 들어간다. 누르기는 원문 칸으로 가는 지름길이다 -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="diagram" class:hide={!ok} class:press={onclick} bind:this={el} {onclick}></div>

<style>
  .diagram { padding: 4px 0; font-family: var(--font); font-size: 16px; line-height: normal; }
  .diagram.hide { display: none; }
  .press { cursor: text; }
</style>
