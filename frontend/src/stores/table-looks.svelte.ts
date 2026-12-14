import { load, save } from '../lib/storage';
import { PLAIN, type Range, type TableLook } from '../lib/table-view';

const KEY = 'tables';

// 표마다 이 기기에서 고른 정렬과 필터
class TableLooks {
  #all = $state.raw<Record<string, TableLook>>(load<Record<string, TableLook>>(KEY, {}));

  get(table: string): TableLook {
    const found = Object.hasOwn(this.#all, table) ? this.#all[table] : undefined;
    return { ...PLAIN, ...found };
  }

  set(table: string, change: Partial<TableLook>): void {
    const next = { ...this.get(table), ...change };
    const { [table]: _, ...rest } = this.#all;
    const plain = next.sort === null && next.date === null && Object.values(next.filters).every((f) => f.length === 0) && Object.keys(next.ranges).length === 0;
    this.#all = plain ? rest : { ...rest, [table]: next };
    save(KEY, this.#all);
  }

  /** 열의 범위 조건. null 이면 지운다 */
  setRange(table: string, col: string, range: Range | null): void {
    const { [col]: _, ...rest } = this.get(table).ranges;
    this.set(table, { ranges: range ? { ...rest, [col]: range } : rest });
  }

  toggle(table: string, col: string, choice: string): void {
    const { filters } = this.get(table);
    const now = filters[col] ?? [];
    const next = now.includes(choice) ? now.filter((c) => c !== choice) : [...now, choice];
    this.set(table, { filters: { ...filters, [col]: next } });
  }
}

export const tableLooks = new TableLooks();
