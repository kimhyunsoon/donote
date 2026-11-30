<script lang="ts">
  import { iconOf } from '../lib/tree';
  import Icon from '../parts/Icon.svelte';
  import { href } from '../stores/route.svelte';
  import { search } from '../stores/search.svelte';
</script>

{#if search.error}
  <p class="note">{search.error}</p>
{:else if search.hits?.length === 0}
  <p class="note">찾는 문서가 없어요</p>
{:else}
  <ul>
    {#each search.hits ?? [] as h (h.path)}
      <li>
        <a href={href({ name: 'doc', path: h.path })}>
          <Icon name={iconOf({ type: 'doc', kind: h.kind })} size={17} />
          <span class="text">
            <span class="title">{h.title}</span>
            {#if h.snippet}<span class="snippet">{h.snippet}</span>{/if}
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/if}

<style>
  .note { padding: 8px; color: var(--text-sub); font-size: 0.9rem; }
  a { display: flex; gap: 8px; min-height: 44px; padding: 7px 8px; border-radius: 6px; }
  a:hover { background: var(--hover); }
  a > :global(svg) { margin-top: 2px; }
  .text { min-width: 0; }
  .title { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .snippet {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: 0.83rem;
    line-height: 1.4;
    color: var(--text-sub);
  }
</style>
