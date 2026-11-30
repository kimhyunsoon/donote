<script lang="ts">
  /** 누르는 칸 안에 있으면 상태는 바깥이 알린다 */
  let { checked, decorative = false }: { checked: boolean; decorative?: boolean } = $props();
</script>

<span class="box" class:checked role={decorative ? undefined : 'img'} aria-hidden={decorative} aria-label={decorative ? undefined : checked ? '완료' : '아직'}>
  {#if checked}
    <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.4l3 3l6-6.6" /></svg>
  {/if}
</span>

<style>
  .box {
    display: inline-grid;
    place-items: center;
    width: 17px;
    height: 17px;
    flex-shrink: 0;
    border: 1.5px solid var(--text-sub);
    border-radius: 4px;
    vertical-align: -3px;
  }
  .checked { background: var(--solid); border-color: var(--solid); }
  svg { width: 14px; height: 14px; fill: none; stroke: var(--on-solid); stroke-width: 2.2; stroke-linecap: round; stroke-linejoin: round; }
</style>
