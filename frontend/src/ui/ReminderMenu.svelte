<script lang="ts">
  import { untrack } from 'svelte';
  import { dateLabel, now as clock } from '../lib/dates';
  import type { MenuItem } from '../lib/menu';
  import { reminderChoices } from '../lib/reminders';
  import DateTimePicker from './DateTimePicker.svelte';
  import Menu from './Menu.svelte';

  interface Props {
    /** 지금의 한국 시각 */
    now?: string;
    focus?: boolean;
    /** 이미 정한 때를 고칠 때 */
    value?: string;
    onpick: (at: string) => void;
    onclose?: () => void;
  }
  let { now = clock(), focus = false, value = '', onpick, onclose }: Props = $props();

  let custom = $state(false);
  let menu: Menu | undefined = $state();
  const choices = untrack(() => reminderChoices(now));
  const items: MenuItem[] = [
    ...choices.map((c) => ({ id: c.id, label: c.label, end: dateLabel(c.at) })),
    { id: 'custom', label: '직접 정하기' },
  ];

  function pick(id: string): void {
    const c = choices.find((x) => x.id === id);
    if (c) onpick(c.at);
    else custom = true;
  }

  export function handleKey(e: KeyboardEvent): boolean {
    return menu?.handleKey(e) ?? false;
  }
</script>

{#if custom}
  <DateTimePicker value={value || choices[1]?.at || now} timed {onpick} />
{:else}
  <Menu bind:this={menu} label="리마인더" {items} {focus} onpick={pick} {onclose} />
{/if}
