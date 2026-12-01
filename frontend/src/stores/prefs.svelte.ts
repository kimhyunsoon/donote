import { load, save } from '../lib/storage';

export type HomeView = 'open' | 'preview';

// 기기마다 다르게 고를 수 있는 것
class Prefs {
  home = $state<HomeView>(load<unknown>('home', 'open') === 'preview' ? 'preview' : 'open');

  setHome(home: HomeView): void {
    this.home = home;
    save('home', home);
  }
}

export const prefs = new Prefs();
