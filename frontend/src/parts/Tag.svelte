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
  .c0 { background: var(--tag0); }
  .c1 { background: var(--tag1); }
  .c2 { background: var(--tag2); }
  .c3 { background: var(--tag3); }
  .c4 { background: var(--tag4); }
  .c5 { background: var(--tag5); }
</style>
