<script lang="ts">
  import { onMount } from 'svelte';
  import PromptInput from '../parts/PromptInput.svelte';
  import { prompt } from '../stores/prompt.svelte';
  import Sheet from './Sheet.svelte';

  let input: PromptInput | undefined = $state();

  onMount(() => input?.focus());
</script>

<Sheet title="요청" onclosed={() => (prompt.open = false)}>
  <PromptInput bind:this={input} rows={5} />
</Sheet>
