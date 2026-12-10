import { hiddenOf, parentsOf } from '../lib/outline';
import type { Block } from '../lib/page';
import { load, save } from '../lib/storage';

export type HomeView = 'open' | 'preview';
export type TreeSheet = 'tree' | 'settings';

function ids(key: string): Set<string> {
  const v = load<unknown>(key, []);
  return new Set(Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);
}

/** 기억하는 펼친 토글의 수 */
const OPENED = 2000;

// 기기마다 다르게 고를 수 있는 것
class Prefs {
  home = $state<HomeView>(load<unknown>('home', 'open') === 'preview' ? 'preview' : 'open');
  /** 넓게 보는 페이지 */
  wide = $state.raw<Set<string>>(ids('wide'));
  /** 트리에서 펼친 페이지 */
  unfolded = $state.raw<Set<string>>(ids('unfolded'));
  /** 펼친 페이지 가운데 연 페이지를 보이려고 저절로 펼친 것. 다른 페이지로 가면 다시 접는다 */
  autoUnfolded = $state.raw<Set<string>>(ids('unfolded-auto'));
  /** 펼친 토글 블럭. 처음 보는 토글은 접혀 있다 */
  opened = $state.raw<Set<string>>(ids('opened'));
  /** 모바일 트리 시트에서 마지막으로 본 쪽 */
  sheet = $state<TreeSheet>(load<unknown>('sheet', 'tree') === 'settings' ? 'settings' : 'tree');
  /** 알림 목록에서 읽지 않은 것만 본다. 끄기 전까지는 켜져 있다 */
  unreadOnly = $state(load<unknown>('notice-unread-only', true) !== false);

  setHome(home: HomeView): void {
    this.home = home;
    save('home', home);
  }

  setWide(id: string, on: boolean): void {
    this.wide = toggled(this.wide, id, on);
    save('wide', [...this.wide]);
  }

  /** 사용자가 직접 펴거나 접은 것. 저절로 펼친 것이었어도 직접 한 것이 된다 */
  setUnfolded(id: string, on: boolean): void {
    this.unfolded = toggled(this.unfolded, id, on);
    save('unfolded', [...this.unfolded]);
    if (this.autoUnfolded.has(id)) this.setAuto(toggled(this.autoUnfolded, id, false));
  }

  /** 연 페이지의 경로(path)만 펼쳐 둔다. 전에 저절로 펼친 것 가운데 경로에 없는 것은 접고, 접혀 있던 경로는 저절로 펼친 것으로 펼친다 */
  followPath(path: readonly string[]): void {
    const keep = new Set(path);
    const gone = [...this.autoUnfolded].filter((id) => !keep.has(id));
    const add = path.filter((id) => !this.unfolded.has(id));
    if (gone.length === 0 && add.length === 0) return;
    const unfolded = new Set(this.unfolded);
    for (const id of gone) unfolded.delete(id);
    for (const id of add) unfolded.add(id);
    this.unfolded = unfolded;
    save('unfolded', [...unfolded]);
    const auto = new Set([...this.autoUnfolded].filter((id) => keep.has(id)));
    for (const id of add) auto.add(id);
    this.setAuto(auto);
  }

  private setAuto(auto: Set<string>): void {
    this.autoUnfolded = auto;
    save('unfolded-auto', [...auto]);
  }

  setOpened(id: string, on: boolean): void {
    const next = toggled(this.opened, id, on);
    // 오래 펼친 것부터 잊는다
    this.opened = new Set([...next].slice(-OPENED));
    save('opened', [...this.opened]);
  }

  /** 접힌 토글 안의 블럭이면 감싼 토글을 편다 */
  reveal(blocks: readonly Block[], id: string): void {
    if (!hiddenOf(blocks, (t) => this.opened.has(t)).has(id)) return;
    for (const p of parentsOf(blocks, id)) if (p.t === 'toggle' && !this.opened.has(p.id)) this.setOpened(p.id, true);
  }

  setUnreadOnly(on: boolean): void {
    this.unreadOnly = on;
    save('notice-unread-only', on);
  }

  setSheet(sheet: TreeSheet): void {
    this.sheet = sheet;
    save('sheet', sheet);
  }
}

function toggled(set: ReadonlySet<string>, id: string, on: boolean): Set<string> {
  const next = new Set(set);
  if (on) next.add(id);
  else next.delete(id);
  return next;
}

export const prefs = new Prefs();
