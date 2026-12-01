<script lang="ts">
  let { height }: { height: number } = $props();
</script>

<span class="photo" style:height="{height}px"></span>

<style>
  .photo { display: block; position: relative; border-radius: var(--r); overflow: hidden; background: linear-gradient(#b9c9d6 0 38%, #dfe3de 38% 52%, #8b9a86 52% 70%, #5f6d5c 70%); }
  .photo::after { content: ''; position: absolute; left: 58%; top: 16%; width: 17%; aspect-ratio: 1; border-radius: 50%; background: #f4ead4; }
</style>
