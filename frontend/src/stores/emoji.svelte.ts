import { POOL } from '../icons/emoji';
import { matchOf } from '../lib/hangul';

type Data = typeof import('../icons/emoji-data');

export interface Group {
  key: string;
  label: string;
  icon: string;
}

// 이모지의 분류와 이름은 고를 때만 불러온다
class EmojiData {
  groups = $state.raw<Group[]>([]);
  /** 분류마다의 이모지 */
  byGroup = $state.raw<string[][]>([]);
  #labels = new Map<string, string>();
  #words = new Map<string, string[]>();
  #loading: Promise<void> | null = null;
  ready = $state(false);

  load(): Promise<void> {
    this.#loading ??= import('../icons/emoji-data').then(
      (d: Data) => {
        const by: string[][] = d.GROUPS.map(() => []);
        for (const [name, group, label, words] of d.EMOJI) {
          by[group]?.push(name);
          this.#labels.set(name, label);
          this.#words.set(name, [label, ...words.split('|')]);
        }
        this.groups = d.GROUPS;
        this.byGroup = by;
        this.ready = true;
      },
      () => {
        // 읽지 못하면 이름 없이 보이고 다음에 다시 불러 본다
        this.#loading = null;
      },
    );
    return this.#loading;
  }

  /** 한국어 이름. 아직 불러오지 않았으면 빈 글 */
  label(name: string): string {
    return this.#labels.get(name) ?? '';
  }

  /** 이름과 태그에 이 말이 든 이모지. 빈 말이면 새 페이지에 붙이는 것들 */
  find(query: string): string[] {
    const q = query.trim();
    if (q === '' || !this.ready) return [...POOL];
    const scored: [string, number][] = [];
    for (const [name, words] of this.#words) {
      const all = words.map((w) => matchOf(w, q)).filter((m) => m >= 0);
      if (all.length > 0) scored.push([name, Math.min(...all)]);
    }
    return [0, 1, 2].flatMap((rank) => scored.filter(([, m]) => m === rank).map(([n]) => n));
  }
}

export const emoji = new EmojiData();
