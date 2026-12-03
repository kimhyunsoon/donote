<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { leave, rise } from '../lib/motion';
  import Button from './Button.svelte';

  interface Props {
    /** 아직 저장하지 못한 내 글 */
    mine: string;
    /** 지금 저장되어 있는 글. 지우거나 다른 페이지로 옮겼으면 null */
    saved: string | null;
    savedAt: string | null;
    /** 어긋난 자리. 블럭이 아닐 때 */
    where?: string;
    title?: string;
    /** 저장된 것이 없을 때의 글 */
    gone?: string;
    /** 내 것을 쓰는 버튼 */
    keep?: string;
    onpick: (which: 'mine' | 'saved') => void;
  }
  let { mine, saved, savedAt, where, title, gone = '이 페이지에 없어요', keep, onpick }: Props = $props();
</script>

<section class="box" aria-label="다른 기기의 변경" in:rise={{ by: 6 }} out:leave={{ by: 0, scale: 1 }}>
  <p class="title">{title ?? (saved === null ? '다른 기기에서 이 블럭을 지우거나 옮겼어요' : '다른 기기에서 먼저 바뀌었어요')}{#if where} <span class="where">{where}</span>{/if}</p>
  <div class="two">
    <div class="side">
      <div class="lab">내가 쓴 글</div>
      <div class="text">{mine}</div>
      <Button variant="primary" onclick={() => onpick('mine')}>{keep ?? (saved === null ? '내 글 남기기' : '내 글 쓰기')}</Button>
    </div>
    <div class="side">
      <div class="lab num">저장된 글{#if savedAt}<span>{dateLabel(savedAt)}</span>{/if}</div>
      <div class="text" class:gone={saved === null}>{saved ?? gone}</div>
      <Button onclick={() => onpick('saved')}>{saved === null ? '그대로 두기' : '저장된 글 쓰기'}</Button>
    </div>
  </div>
</section>

<style>
  .box { border: 1.5px solid var(--ink); border-radius: 12px; padding: 14px 18px 18px; background: var(--panel); }
  .title { font-weight: 600; margin-bottom: 12px; }
  .where { margin-left: 10px; color: var(--sub); font-weight: 400; }
  .two { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(240px, 100%), 1fr)); gap: 14px; }
  .side { display: flex; flex-direction: column; min-width: 0; border: 1px solid var(--line); border-radius: var(--r); padding: 12px 14px; background: var(--raise); }
  .lab { font-size: var(--fs-small); color: var(--sub); }
  .lab span { margin-left: 8px; }
  .text { flex: 1; margin: 4px 0 14px; white-space: pre-wrap; }
  .gone { color: var(--sub); }
  .side :global(button) { align-self: flex-start; }
</style>
