<script lang="ts">
  import { nowDoing, type Job } from '../lib/chat';

  let { job }: { job: Job } = $props();

  // 지난 일은 마지막 몇 줄만 보인다
  const past = $derived((job.events ?? []).slice(0, -1).slice(-4));
</script>

<div class="progress" role="status">
  {#each past as e (e.seq)}<p class="past">{e.text}</p>{/each}
  <p class="now"><span class="dot" aria-hidden="true"></span><span>{nowDoing(job)}</span></p>
</div>

<style>
  p { font-size: 0.93rem; overflow-wrap: anywhere; }
  .past { padding-left: 18px; color: var(--text-sub); }
  .now { display: flex; gap: 10px; }
  .dot { width: 8px; height: 8px; margin-top: 0.45em; flex-shrink: 0; border-radius: 50%; background: var(--focus); animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.25; } }
</style>
