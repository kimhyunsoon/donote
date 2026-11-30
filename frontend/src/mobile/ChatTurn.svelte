<script lang="ts">
  import { isActive, type Job } from '../lib/chat';
  import { labelOf } from '../lib/tree';
  import MdBody from '../parts/MdBody.svelte';
  import Progress from '../parts/Progress.svelte';
  import TurnActions from '../parts/TurnActions.svelte';
  import { library } from '../stores/library.svelte';
  import RefCard from './RefCard.svelte';

  interface Props {
    job: Job;
    last: boolean;
    onchanges: (id: number) => void;
  }
  let { job, last, onchanges }: Props = $props();

  const scope = $derived(job.scopePath === null ? null : library.find(job.scopePath));
</script>

<article>
  <div class="asked">
    {#if scope}<p class="scope">{labelOf(scope)}</p>{/if}
    <p class="text">{job.prompt}</p>
  </div>
  {#if isActive(job)}
    <Progress {job} />
  {:else if job.error}
    <p class="error" class:calm={job.status === 'cancelled'} role="status">{job.error}</p>
  {:else if job.reply}
    <div class:reverted={job.status === 'reverted'}><MdBody text={job.reply} files={job.files} compact /></div>
  {/if}
  {#each job.refs as target (target.path)}<RefCard {target} />{/each}
  <TurnActions {job} {last} onchanges={() => onchanges(job.id)} />
</article>

<style>
  article { display: flex; flex-direction: column; gap: 12px; padding: 20px 0; }
  article + :global(article) { border-top: 1px solid var(--border); }
  .asked { padding: 12px 16px; border-radius: 16px; background: var(--side); }
  .text { white-space: pre-wrap; overflow-wrap: anywhere; font-weight: 600; }
  .scope { font-size: 0.87rem; color: var(--text-sub); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .reverted { opacity: 0.6; }
  .error { padding: 10px 14px; border-left: 3px solid var(--danger); overflow-wrap: anywhere; }
  .error.calm { border-color: var(--border); color: var(--text-sub); }
</style>
