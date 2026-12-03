<script lang="ts">
  /** value 는 0 에서 1. null 이면 끝을 알 수 없는 진행 */
  let { value, label }: { value: number | null; label: string } = $props();

  const percent = $derived(value === null ? null : Math.round(Math.min(1, Math.max(0, value)) * 100));
</script>

<div class="bar" role="progressbar" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent ?? undefined}>
  <i class:move={percent === null} style:width={percent === null ? undefined : `${percent}%`}></i>
</div>

<style>
  .bar { height: 4px; border-radius: 4px; background: var(--line); overflow: hidden; }
  i { display: block; height: 100%; border-radius: 4px; background: var(--ink); transition: width var(--t) var(--ease); }
  .move { width: 30%; animation: move var(--t-loop) ease-in-out infinite; }
  @keyframes move { from { transform: translateX(-100%); } to { transform: translateX(340%); } }
  /* 움직임을 줄이면 도는 대신 옅은 막대로 멈춰 있는다 */
  @media (prefers-reduced-motion: reduce) {
    .move { width: 100%; opacity: 0.35; animation: none; }
  }
</style>
