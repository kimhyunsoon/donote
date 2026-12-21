<script lang="ts">
  import { layerLabel, type Layer } from '../../lib/pensieve';

  // 기억의 가장 큰 분류. 회사는 진한 바탕, 팀은 색 바탕, 개인은 테두리로 나눈다
  let { layer, name }: { layer: Layer | undefined; name?: string } = $props();
  const kind = $derived(layer === 'all' ? 'all' : layerLabel(layer, name) ? 'team' : 'mine');
</script>

<span class="tier {kind}">{layerLabel(layer, name) ?? '개인'}</span>

<style>
  .tier { max-width: 100%; overflow: hidden; text-overflow: ellipsis; padding: 0 8px; border: 1px solid transparent; border-radius: var(--rc); font-weight: 600; white-space: nowrap; }
  .all { background: var(--ink); color: var(--bg); }
  .team { background: var(--g2); color: var(--gi); }
  .mine { border-color: var(--focus); color: var(--ink); }
</style>
