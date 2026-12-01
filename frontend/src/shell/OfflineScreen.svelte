<script lang="ts">
  import { checkSession } from '../lib/auth';
  import { network } from '../stores/network.svelte';
  import { session } from '../stores/session.svelte';
  import Offline from '../ui/Offline.svelte';

  let busy = $state(false);

  async function retry(): Promise<void> {
    busy = true;
    await network.check();
    if (!network.down && session.state === 'unreachable') await checkSession();
    busy = false;
  }
</script>

<div class="screen"><Offline network={!network.online} {busy} onretry={() => void retry()} /></div>

<style>
  .screen { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 24px; background: var(--bg); }
</style>
