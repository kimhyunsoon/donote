<script lang="ts">
  import { isActive, type Job } from '../lib/chat';
  import { labelOf } from '../lib/tree';
  import Changes from '../parts/Changes.svelte';
  import Icon from '../parts/Icon.svelte';
  import MdBody from '../parts/MdBody.svelte';
  import Progress from '../parts/Progress.svelte';
  import TurnActions from '../parts/TurnActions.svelte';
  import { library } from '../stores/library.svelte';
  import { href } from '../stores/route.svelte';
  import RefCard from './RefCard.svelte';

  let { job, last }: { job: Job; last: boolean } = $props();

  let open = $state(false);

  const scope = $derived(job.scopePath === null ? null : library.find(job.scopePath));
</script>

<article class="turn">
  <div class="asked">
    {#if scope}<a class="scope" href={href({ name: 'doc', path: scope.path })}><Icon name="doc" size={14} /><span>{labelOf(scope)}</span></a>{/if}
    <p>{job.prompt}</p>
  </div>
  {#if isActive(job)}
    <Progress {job} />
  {:else if job.error}
    <p class="error" class:calm={job.status === 'cancelled'} role="status">{job.error}</p>
  {:else if job.reply}
    <div class="reply" class:reverted={job.status === 'reverted'}><MdBody text={job.reply} files={job.files} compact /></div>
  {/if}
  {#each job.refs as target (target.path)}<RefCard {target} />{/each}
  <TurnActions {job} {last} {open} onchanges={() => (open = !open)} />
  {#if open}<div class="changes"><Changes jobId={job.id} /></div>{/if}
</article>

<style>
  .turn { display: flex; flex-direction: column; gap: 10px; }
  .asked { align-self: flex-end; max-width: 92%; padding: 8px 12px; border-radius: 12px; background: var(--hover); }
  .asked p { white-space: pre-wrap; overflow-wrap: anywhere; }
  .scope { display: flex; align-items: center; gap: 6px; font-size: 0.83rem; color: var(--text-sub); }
  .scope span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .scope:hover { text-decoration: underline; }
  .reverted { opacity: 0.6; }
  .error { padding: 8px 12px; border-left: 3px solid var(--danger); overflow-wrap: anywhere; }
  .error.calm { border-color: var(--border); color: var(--text-sub); }
  .changes { padding: 12px; border: 1px solid var(--border); border-radius: 10px; }
</style>
