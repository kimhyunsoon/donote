<script lang="ts">
  import { checkSession } from '../lib/auth';
  import { fade, leave } from '../lib/motion';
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

<!-- 연결되면 바로 걷히고 모습만 옅어진다 -->
<div class="screen" in:fade out:leave={{ by: 0, scale: 1 }}><Offline network={!network.online} {busy} onretry={() => void retry()} /></div>

<style>
  .screen { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 24px; background: var(--bg); }
</style>
