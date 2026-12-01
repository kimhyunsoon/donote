<script lang="ts">
  import type { Kind } from '../lib/kinds';

  let { kind }: { kind: Pick<Kind, 'name' | 'color'> } = $props();
</script>

<span class="tag g{kind.color}">{kind.name}</span>

<style>
  .tag {
    display: inline-block;
    max-width: 100%;
    padding: 1px 10px;
    border-radius: var(--rt);
    font-size: var(--fs-small);
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    vertical-align: middle;
  }
</style>
