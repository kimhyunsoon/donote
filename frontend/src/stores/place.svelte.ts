// 앱을 껐다 켜면 마지막으로 보던 페이지와 블럭으로 돌아간다
import { load, save } from '../lib/storage';
import { pages } from './pages.svelte';
import { router } from './route.svelte';
import { spots } from './spot.svelte';

const KEY = 'place';
/** 자리를 적기까지 기다리는 사이(ms). 스크롤하는 동안 매번 적지 않는다 */
const WAIT = 400;

interface Place {
  page: string;
  block: string | null;
  /** 블럭의 위 끝에서 화면 위까지 내려간 만큼(px) */
  dy?: number;
}

const saved = load<Place | null>(KEY, null);
/** 주소 없이 켰을 때만 돌아간다. 알림이나 링크로 켜면 그 주소로 간다 */
const cold = ['', '#', '#/'].includes(location.hash);

class Places {
  #tried = false;
  /** 돌아가는 중인 페이지. 열리지 않으면 조용히 홈으로 간다 */
  #back: string | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** 잠시 열지 못해 홈으로 왔다. 그 홈은 적은 자리를 지우지 않는다 */
  #keep = false;

  /** 로그인한 뒤 한 번 */
  restore(): void {
    if (this.#tried) return;
    this.#tried = true;
    if (!cold || !saved || !/^p_[a-z0-9]+$/.test(saved.page)) return;
    this.#back = saved.page;
    spots.go(saved.page, saved.block ? { block: saved.block } : null, { quiet: true, replace: true, dy: saved.dy ?? 0 });
  }

  /** 페이지를 여는 결과를 본다 */
  opened(): void {
    if (this.#back === null || pages.id !== this.#back) return;
    if (pages.state === 'missing' || pages.state === 'error') {
      this.#back = null;
      // 잠시 열지 못한 것이면 다음에 켤 때 다시 간다
      if (pages.state === 'missing') save(KEY, null);
      else this.#keep = true;
      router.replace({ name: 'home' });
    } else if (pages.state === 'ready') {
      this.#back = null;
      this.later();
    }
  }

  /** 다른 곳으로 옮겨 갔다. 아직 앞 페이지의 블럭이 그려져 있으므로 블럭은 나중에 적는다 */
  moved(): void {
    clearTimeout(this.#timer);
    // 돌아가기 전의 홈은 지나가는 자리라 적은 것을 지우지 않는다
    if (cold && !this.#tried) return;
    const view = router.current;
    // 돌아가는 페이지가 열리기 전에 다른 곳으로 갔다
    if (view.name !== 'page' || view.id !== this.#back) this.#back = null;
    const keep = this.#keep;
    this.#keep = false;
    if (view.name === 'home') {
      if (!keep) save(KEY, null);
    } else if (view.name === 'page' && this.#back === null) save(KEY, { page: view.id, block: null });
  }

  /** 지금 보는 페이지와 블럭을 적는다. 쓰는 블럭이 있으면 그것, 없으면 화면 위에 보이는 블럭이다 */
  note(): void {
    clearTimeout(this.#timer);
    const view = router.current;
    if (view.name !== 'page' || view.id !== pages.editor?.id || this.#back !== null) return;
    const at = spot();
    if (at !== null) save(KEY, { page: view.id, ...at });
  }

  /** 잠시 뒤에 적는다 */
  later(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.note(), WAIT);
  }

  forget(): void {
    save(KEY, null);
  }
}

/** 쓰는 블럭이 있으면 그것, 없으면 화면 위에 보이는 블럭과 그 블럭이 화면 위로 넘어간 만큼. focus 가 거짓이면 쓰는 블럭은 보지 않는다 */
export function spot(focus = true): { block: string; dy: number } | null {
  const first = document.querySelector<HTMLElement>('main [data-block]');
  const scroller = first?.closest<HTMLElement>('[data-scroll]');
  if (!first || !scroller) return null;
  const top = scroller.getBoundingClientRect().top + (parseFloat(getComputedStyle(scroller).scrollPaddingTop) || 0);
  const focused = focus ? document.activeElement?.closest<HTMLElement>('main [data-block]') : null;
  const at = focused ?? [...document.querySelectorAll<HTMLElement>('main [data-block]')].find((b) => b.getBoundingClientRect().bottom > top);
  if (!at?.dataset.block) return null;
  return { block: at.dataset.block, dy: focused ? 0 : Math.round(top - at.getBoundingClientRect().top) };
}

export const places = new Places();
