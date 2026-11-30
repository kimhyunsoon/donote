<script lang="ts">
  import type { MdDoc } from '../lib/doc';
  import { edits } from '../stores/edits.svelte';
  import MdBody from './MdBody.svelte';

  let { doc }: { doc: MdDoc } = $props();
</script>

<MdBody text={doc.text} files={doc.files} check={(line, checked) => edits.checkbox(doc, line, checked)} />
