// 뒤로 가기나 앞으로 가기로 돌아온 화면은 떠날 때 보던 자리에서, 새로 연 화면은 맨 위에서 보인다
import { tick } from 'svelte';
import { spot } from './place.svelte';
import { parse, router } from './route.svelte';
import { spots } from './spot.svelte';

interface Seen {
  /** 페이지였으면 그 페이지와 화면 위에 보이던 블럭 */
  page: { id: string; block: string; dy: number } | null;
  top: number;
}

/** 오래 쓰면 끝없이 늘지 않게 이만큼만 기억한다 */
const MAX = 100;
const seen = new Map<number, Seen>();

function scroller(): HTMLElement | null {
  return document.querySelector('main')?.closest<HTMLElement>('[data-scroll]') ?? null;
}

router.onmove((from, to, back, stay) => {
  const box = scroller();
  if (!box) return;
  const view = router.current;
  // 첫 블럭이 아직 화면 위에 닿지 않았으면 제목이 보이던 자리라 블럭 대신 스크롤 높이로 맞춘다
  const at = view.name === 'page' ? spot(false) : null;
  seen.delete(from);
  seen.set(from, { page: view.name === 'page' && at && at.dy >= 0 ? { id: view.id, ...at } : null, top: box.scrollTop });
  if (seen.size > MAX) seen.delete(seen.keys().next().value as number);

  // 같은 화면에서 상태만 바꾸면 보던 자리에 그대로 있는다
  if (stay) return;

  // 열어 둔 페이지는 바로 그려져 옛 화면의 스크롤이 남는다. 그래서 먼저 맨 위로 올린다
  box.scrollTop = 0;
  const was = back ? seen.get(to) : undefined;
  if (!was) return;
  const now = parse(location.hash);
  // 페이지는 다시 불러오면 높이가 바뀔 수 있어 블럭을 기준으로 맞춘다
  if (was.page && now.name === 'page' && now.id === was.page.id) spots.expect(was.page.id, was.page.block, was.page.dy);
  else if (!was.page && was.top > 0) void tick().then(() => (box.scrollTop = was.top));
});
