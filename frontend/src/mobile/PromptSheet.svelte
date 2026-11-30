<script lang="ts">
  import { onMount } from 'svelte';
  import PromptInput from '../parts/PromptInput.svelte';
  import { prompt } from '../stores/prompt.svelte';
  import Sheet from './Sheet.svelte';

  let input: PromptInput | undefined = $state();
  let sheet: Sheet | undefined = $state();

  onMount(() => input?.focus());
</script>

<Sheet bind:this={sheet} title="요청" onclosed={() => (prompt.open = false)}>
  <PromptInput bind:this={input} rows={5} onsent={() => sheet?.close()} />
</Sheet>
