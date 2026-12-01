<script lang="ts">
  let { checked, label }: { checked: boolean; label: string } = $props();
</script>

<span class="box" class:on={checked} role="img" aria-label={label}></span>

<style>
  .box { display: grid; place-items: center; width: 20px; height: 20px; flex-shrink: 0; border: 1.5px solid var(--sub); border-radius: var(--rc); }
  .on { background: var(--acc); border-color: transparent; }
  .on::after { content: ''; width: 5px; height: 10px; border: solid var(--on); border-width: 0 2px 2px 0; transform: translateY(-1px) rotate(45deg); }
</style>
