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
  /** 펼친 토글 블럭. 처음 보는 토글은 접혀 있다 */
  opened = $state.raw<Set<string>>(ids('opened'));
  /** 모바일 트리 시트에서 마지막으로 본 쪽 */
  sheet = $state<TreeSheet>(load<unknown>('sheet', 'tree') === 'settings' ? 'settings' : 'tree');

  setHome(home: HomeView): void {
    this.home = home;
    save('home', home);
  }

  setWide(id: string, on: boolean): void {
    this.wide = toggled(this.wide, id, on);
    save('wide', [...this.wide]);
  }

  setUnfolded(id: string, on: boolean): void {
    this.unfolded = toggled(this.unfolded, id, on);
    save('unfolded', [...this.unfolded]);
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
