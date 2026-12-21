<script lang="ts">
  import { onMount } from 'svelte';
  import { explain, type Account, type Team } from '../../lib/admin';
  import { api } from '../../lib/api';
  import { fade } from '../../lib/motion';
  import { router, type AdminPart } from '../../stores/route.svelte';
  import Button from '../../ui/Button.svelte';
  import Segmented from '../../ui/Segmented.svelte';
  import AdminAccounts from './AdminAccounts.svelte';
  import AdminCompany from './AdminCompany.svelte';
  import AdminTeams from './AdminTeams.svelte';

  const PARTS: { value: AdminPart; label: string }[] = [
    { value: 'accounts', label: '계정' },
    { value: 'teams', label: '팀' },
    { value: 'company', label: '회사' },
  ];

  let { part }: { part: AdminPart } = $props();

  let accounts = $state.raw<Account[] | null>(null);
  let teams = $state.raw<Team[]>([]);
  let error = $state('');

  async function load(): Promise<void> {
    try {
      const [a, t] = await Promise.all([api<{ accounts: Account[] }>('/api/admin/accounts'), api<{ teams: Team[] }>('/api/admin/teams')]);
      accounts = a.accounts;
      teams = t.teams;
      error = '';
    } catch (e) {
      error = explain(e);
    }
  }

  onMount(() => void load());

</script>

<div class="part">
  <Segmented small label="관리할 것" options={PARTS} value={part} onchange={(v) => router.go({ name: 'admin', part: v })} />
</div>
{#if error}
  <div class="note" in:fade>
    <p>{error}</p>
    <Button onclick={() => void load()}>다시 시도</Button>
  </div>
{:else if accounts}
  {#if part === 'accounts'}
    <AdminAccounts {accounts} {teams} onchanged={load} />
  {:else if part === 'teams'}
    <AdminTeams {teams} onchanged={load} />
  {:else}
    <AdminCompany />
  {/if}
{/if}

<style>
  .part { margin: 20px 0 16px; }
  .note { display: flex; flex-direction: column; align-items: center; gap: 16px; padding-top: 12vh; color: var(--sub); text-align: center; }
</style>
