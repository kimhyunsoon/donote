<script lang="ts">
  import { flip } from 'svelte/animate';
  import { isActive, keptNote, noteOf, type Job } from '../lib/job';
  import { duration, fade, leave } from '../lib/motion';
  import { iconOf, titleOf } from '../lib/page';
  import { ask } from '../stores/ask.svelte';
  import { claude } from '../stores/claude.svelte';
  import { pages } from '../stores/pages.svelte';
  import { requests } from '../stores/requests.svelte';
  import { href, router } from '../stores/route.svelte';
  import AnswerCard from '../ui/AnswerCard.svelte';
  import RequestBox from '../ui/RequestBox.svelte';
  import ResultCard from '../ui/ResultCard.svelte';

  interface Props {
    /** 이어서 요청할 창을 연다 */
    onfollow: () => void;
    /** AI 창이 진행 중인 요청을 보여 주는 동안에는 진행 카드를 띄우지 않는다 */
    quiet?: boolean;
  }
  let { onfollow, quiet = false }: Props = $props();

  /** 바뀐 것을 알리는 카드는 이만큼 뒤에 닫힌다 */
  const SHOWN = 15_000;

  // 열린 페이지의 블럭에 보이는 것은 뺀다
  const going = $derived(
    quiet ? [] : requests.active.filter((j) => requests.isMine(j.id) && !(j.block !== null && pages.editor?.get(j.block) !== undefined)),
  );
  const list = $derived<Job[]>([...requests.cards, ...going]);

  let over = $state(false);
  let height = $state(0);

  // 떠 있는 알림이 카드를 가리지 않게 한다
  $effect(() => {
    const root = document.documentElement;
    root.style.setProperty('--cards', list.length > 0 ? `${height}px` : '0px');
    return () => root.style.removeProperty('--cards');
  });

  // 보고 있거나 눌러 들어온 동안에는 닫지 않는다
  $effect(() => {
    if (over) return;
    const timers = requests.cards.filter((j) => j.status === 'done' && j.changed).map((j) => setTimeout(() => requests.dismiss(j.id), SHOWN));
    return () => timers.forEach(clearTimeout);
  });

  const phaseOf = (j: Job): string => (isActive(j) ? 'going' : j.status === 'done' ? (j.changed ? 'changed' : 'answer') : 'failed');

  // 진행 중이거나 문서를 고친 카드는 누르면 요청한 페이지로 간다. 카드 안의 단추는 제 일만 한다
  const linked = (j: Job): boolean => j.page !== null && (isActive(j) || (j.status === 'done' && j.changed));

  function open(e: MouseEvent, j: Job): void {
    if (j.page === null || (e.target as HTMLElement).closest('button')) return;
    router.go({ name: 'page', id: j.page.id });
  }

  function follow(j: Job): void {
    requests.dismiss(j.id);
    ask.continue(j);
    onfollow();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="cards"
  bind:offsetHeight={height}
  onpointerenter={() => (over = true)}
  onpointerleave={() => (over = false)}
  onfocusin={() => (over = true)}
  onfocusout={() => (over = false)}
>
  {#each list as j (j.id)}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="card" class:linked={linked(j)} onclick={linked(j) ? (e) => open(e, j) : undefined} animate:flip={{ duration: duration('--t') }} out:leave={{ kind: 'toast' }}>
      <!-- 진행이 결과로 바뀌면 새 카드가 옅게 나타난다 -->
      {#key phaseOf(j)}<div in:fade>
      {#if isActive(j)}
        <div class="pop going">
          <RequestBox note={noteOf(j)} value={null} keyed={false} stopping={requests.stopping(j.id)} oncancel={() => void requests.cancel(j.id)}><span class="prompt">{j.prompt}</span></RequestBox>
        </div>
      {:else if j.status === 'done' && !j.changed}
        <AnswerCard
          question={j.prompt}
          answer={j.reply ?? ''}
          pages={j.refs.map((p) => ({ label: titleOf(p), href: href({ name: 'page', id: p.id }), emoji: iconOf(p) }))}
          onfollow={claude.blocked ? undefined : () => follow(j)}
          onclose={() => requests.dismiss(j.id)}
        />
      {:else if j.status === 'done'}
        <ResultCard message={j.reply || '문서를 고쳤어요.'} note={keptNote(j)} onclose={() => requests.dismiss(j.id)} />
      {:else}
        <ResultCard message={j.error ?? '요청을 끝내지 못했어요.'} note={j.prompt} bad action={claude.blocked ? undefined : '다시 하기'} onaction={() => void requests.retry(j)} onclose={() => requests.dismiss(j.id)} />
      {/if}
      </div>{/key}
    </div>
  {/each}
</div>

<style>
  .cards { display: flex; flex-direction: column; gap: 12px; }
  .going { padding: 0; }
  .going :global(.box) { border: 0; border-radius: var(--r2); background: none; }
  .prompt { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; font-size: var(--fs-menu); }
  .linked { cursor: pointer; }
  .card { animation: toast-in var(--t-pop) var(--ease-pop); }
</style>
