<script lang="ts">
  import Bar from './Bar.svelte';

  let { label, value }: { label: string; value: number | null } = $props();
</script>

<div class="frame">
  <div class="row"><span class="grow">{label}</span>{#if value !== null}<span class="num sub">{Math.round(value * 100)}%</span>{/if}</div>
  <Bar {value} {label} />
</div>

<style>
  .row { display: flex; gap: 10px; margin-bottom: 10px; }
</style>
