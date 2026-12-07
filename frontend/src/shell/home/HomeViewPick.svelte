<script lang="ts">
  import { prefs } from '../../stores/prefs.svelte';
  import Segmented from '../../ui/Segmented.svelte';
</script>

<Segmented round label="홈 보기" options={[{ value: 'open', label: '펼침' }, { value: 'preview', label: '미리보기' }]} value={prefs.home} onchange={(h) => prefs.setHome(h)} />
