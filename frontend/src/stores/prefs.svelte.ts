import { load, save } from '../lib/storage';

export type HomeView = 'open' | 'preview';
export type TreeSheet = 'tree' | 'settings';

function ids(key: string): Set<string> {
  const v = load<unknown>(key, []);
  return new Set(Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : []);
}

// 기기마다 다르게 고를 수 있는 것
class Prefs {
  home = $state<HomeView>(load<unknown>('home', 'open') === 'preview' ? 'preview' : 'open');
  /** 넓게 보는 페이지 */
  wide = $state.raw<Set<string>>(ids('wide'));
  /** 트리에서 펼친 페이지 */
  unfolded = $state.raw<Set<string>>(ids('unfolded'));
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
