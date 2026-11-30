<script lang="ts">
  import type { CalDoc } from '../lib/doc';
  import { fromDoc } from '../lib/events';
  import { calState } from '../stores/calendar.svelte';
  import CalendarView from './CalendarView.svelte';

  let { doc }: { doc: CalDoc } = $props();

  const entries = $derived(fromDoc(doc.path, doc.rev, doc.data?.events ?? []));
</script>

<CalendarView cal={calState(doc.path, entries)} {entries} title={doc.title} />
