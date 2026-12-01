<script lang="ts">
  /** 선택지의 순서로 색이 정해진다 */
  let { label, index }: { label: string; index: number } = $props();
</script>

<span class="tag c{Math.max(0, index) % 6}">{label}</span>

<style>
  .tag {
    display: inline-block;
    max-width: 100%;
    padding: 0 8px;
    border-radius: 5px;
    font-size: 0.87rem;
    line-height: 1.6;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: middle;
  }
  .c0 { background: var(--g4); color: var(--gi); }
  .c1 { background: var(--g6); color: var(--gi); }
  .c2 { background: var(--g1); color: var(--gi); }
  .c3 { background: var(--g2); color: var(--gi); }
  .c4 { background: var(--g7); color: var(--gi); }
  .c5 { background: var(--g5); color: var(--gi); }
</style>
