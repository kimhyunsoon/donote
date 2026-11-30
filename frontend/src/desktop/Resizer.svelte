<script lang="ts">
  interface Props {
    label: string;
    value: number;
    range: { min: number; max: number };
    /** 오른쪽으로 끌 때 넓어지면 1, 좁아지면 -1 */
    direction: 1 | -1;
    onresize: (width: number) => void;
    oncommit: () => void;
  }
  let { label, value, range, direction, onresize, oncommit }: Props = $props();

  let from: { x: number; width: number } | null = null;

  function down(e: PointerEvent): void {
    from = { x: e.clientX, width: value };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function move(e: PointerEvent): void {
    if (from) onresize(from.width + (e.clientX - from.x) * direction);
  }

  function up(): void {
    if (!from) return;
    from = null;
    oncommit();
  }

  function key(e: KeyboardEvent): void {
    const step = e.key === 'ArrowRight' ? 16 : e.key === 'ArrowLeft' ? -16 : 0;
    if (step === 0) return;
    e.preventDefault();
    onresize(value + step * direction);
    oncommit();
  }
</script>

<!-- 폭 조절 손잡이는 초점을 받는 separator 다 (ARIA window splitter) -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="resizer"
  role="separator"
  tabindex="0"
  aria-label={label}
  aria-orientation="vertical"
  aria-valuenow={value}
  aria-valuemin={range.min}
  aria-valuemax={range.max}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onkeydown={key}
></div>

<style>
  .resizer {
    position: relative;
    width: 1px;
    flex-shrink: 0;
    background: var(--border);
    cursor: col-resize;
    touch-action: none;
    z-index: 10;
  }
  /* 선은 1px 이지만 잡는 폭은 넓게 둔다 */
  .resizer::before { content: ''; position: absolute; inset: 0 -5px; }
  .resizer:hover, .resizer:active { background: var(--text-sub); }
  @media (pointer: coarse) {
    .resizer::before { inset: 0 -22px; }
  }
</style>
