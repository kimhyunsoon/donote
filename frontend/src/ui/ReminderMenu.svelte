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
    /** 지울 수 있을 때 */
    onremove?: () => void;
    onclose?: () => void;
  }
  let { now = clock(), focus = false, value = '', onpick, onremove, onclose }: Props = $props();

  let custom = $state(false);
  let menu: Menu | undefined = $state();
  const choices = untrack(() => reminderChoices(now));
  const items = $derived<MenuItem[]>([
    ...choices.map((c) => ({ id: c.id, label: c.label, end: dateLabel(c.at), checked: c.at === value })),
    { id: 'custom', label: '직접 정하기' },
    ...(onremove ? [{ id: 'remove', label: '리마인더 지우기', danger: true }] : []),
  ]);

  function pick(id: string): void {
    const c = choices.find((x) => x.id === id);
    if (c) onpick(c.at);
    else if (id === 'remove') onremove?.();
    else custom = true;
  }

  export function handleKey(e: KeyboardEvent): boolean {
    return menu?.handleKey(e) ?? false;
  }
</script>

{#if custom}
  <DateTimePicker value={value > now ? value : (choices[1]?.at ?? now)} timed after={now} {onpick} />
{:else}
  <Menu bind:this={menu} label="리마인더" cap={value ? dateLabel(value) : undefined} {items} {focus} onpick={pick} {onclose} />
{/if}
