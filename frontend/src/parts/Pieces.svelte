<script lang="ts">
  import { dateLabel } from '../lib/dates';
  import { split } from '../lib/links';
  import { own, type Page, type Piece } from '../lib/page';
  import { users } from '../stores/users.svelte';
  import Icon from '../ui/Icon.svelte';
  import FileChip from './FileChip.svelte';
  import InlineIcon from './InlineIcon.svelte';
  import MemoryLink from './MemoryLink.svelte';
  import PageLink from './PageLink.svelte';
  import UploadChip from './UploadChip.svelte';

  /** live 가 아니면 사용자 이름을 page 의 것으로만 보인다 */
  let { page, pieces, live = true }: { page: Page; pieces: readonly Piece[]; live?: boolean } = $props();
  const userName = (id: number): string | undefined => (live ? users.name(page.users, id) : own(page.users, String(id)));
</script>

{#snippet words(text: string)}{#each split(text) as s, j (j)}{#if s.href}<a class="link" href={s.href} target="_blank" rel="noopener noreferrer">{s.text}</a>{:else}{s.text}{/if}{/each}{/snippet}

<!-- 글의 줄바꿈과 빈칸이 그대로 보이므로 조각 사이에 줄을 나누지 않는다 -->
<span class="pieces">{#each pieces as p, i (i)}{#if typeof p === 'string'}{@render words(p)}{:else if 's' in p}{#if p.b && p.code}<strong><code>{@render words(p.s)}</code></strong>{:else if p.b}<strong>{@render words(p.s)}</strong>{:else}<code>{@render words(p.s)}</code>{/if}{:else if 'user' in p}<span class="men">@{userName(p.user) ?? '없는 사용자'}</span>{:else if 'page' in p}<PageLink inline page={own(page.pages, p.page)} />{:else if 'child' in p}<PageLink inline page={own(page.pages, p.child)} />{:else if 'file' in p}<FileChip id={p.file} file={own(page.files, p.file)} />{:else if 'up' in p}<UploadChip up={p.up} />{:else if 'icon' in p}<InlineIcon name={p.icon} />{:else if 'memory' in p}<MemoryLink id={p.memory} />{:else}<span class="when num"><Icon name="bell-ringing" size={16} />{dateLabel(p.remind)}</span>{/if}{/each}</span>

<style>
  .pieces { white-space: pre-wrap; overflow-wrap: anywhere; }
  /* 글 사이에서는 줄 높이를 지키고 누르는 곳만 넓힌다 */
  .pieces :global(.file) { overflow: visible; border-radius: 6px; }
  .pieces :global(.file > .main), .pieces :global(.file > .save) { position: relative; min-height: 0; }
  .pieces :global(.file > .main) { padding: 1px 8px; }
  .pieces :global(a.main)::after, .pieces :global(a.save)::after { content: ''; position: absolute; inset: calc((26px - var(--tap)) / 2) 0; }
  .when { display: inline-flex; align-items: center; gap: 4px; vertical-align: bottom; white-space: nowrap; }
</style>
