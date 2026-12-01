<script lang="ts">
  import { untrack } from 'svelte';
  import { dateLabel, dayOf, timeOf, today } from '../lib/dates';
  import Button from './Button.svelte';
  import MonthPicker from './MonthPicker.svelte';
  import TimePicker from './TimePicker.svelte';
  import Toggle from './Toggle.svelte';

  interface Props {
    /** `2026-12-01` 이나 `2026-12-01T14:00`. 없으면 빈 글 */
    value: string;
    /** 시각이 꼭 있어야 하는지 */
    timed?: boolean;
    /** 이때보다 뒤여야 한다 */
    after?: string;
    /** 값을 비울 수 있는지 */
    clearable?: boolean;
    onpick: (value: string) => void;
    onclear?: () => void;
  }
  let { value, timed = false, after = '', clearable = false, onpick, onclear }: Props = $props();

  let day = $state(untrack(() => (value ? dayOf(value) : today())));
  let time = $state(untrack(() => (value && timeOf(value)) || (timed ? '09:00' : '')));
  const result = $derived(time ? `${day}T${time}` : day);
  const past = $derived(after !== '' && result <= after);
</script>

<div class="dt">
  <div class="cols" class:only={time === ''}>
    <MonthPicker value={day} onpick={(d) => (day = d)} />
    {#if time}<div class="side"><TimePicker value={time} onpick={(t) => (time = t)} /></div>{/if}
  </div>
  {#if !timed}
    <div class="opt"><span class="grow">시각 넣기</span><Toggle label="시각 넣기" checked={time !== ''} onchange={(on) => (time = on ? '09:00' : '')} /></div>
  {/if}
  <div class="foot">
    <span class="num grow" class:sub={past}>{dateLabel(result)}{past ? ' (지난 때)' : ''}</span>
    {#if clearable}<Button small variant="ghost" onclick={onclear}>비우기</Button>{/if}
    <Button small variant="primary" disabled={past} onclick={() => onpick(result)}>정하기</Button>
  </div>
</div>

<style>
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 116px; gap: 10px; }
  .cols.only { grid-template-columns: minmax(0, 1fr); }
  /* 시각 목록은 달력의 높이를 따른다 */
  .side { position: relative; border-left: 1px solid var(--line); }
  .side > :global(*) { position: absolute; inset: 0 0 0 8px; }
  .opt { display: flex; align-items: center; min-height: 44px; padding: 0 10px; margin-top: 6px; border-top: 1px solid var(--line); font-size: var(--fs-menu); }
  .foot { display: flex; align-items: center; gap: 6px; padding: 8px 2px 0 10px; border-top: 1px solid var(--line); font-size: var(--fs-menu); font-weight: 500; }
  .cols + .foot { margin-top: 6px; }
  @media (max-width: 400px) {
    .cols { grid-template-columns: minmax(0, 1fr) 92px; gap: 4px; }
  }
</style>
