import type { Column, TableDoc, View } from '../lib/doc';
import { isActive, type Filters, type Sort } from '../lib/rows';
import { load, save } from '../lib/storage';

interface Saved {
  view: number;
  sort: Sort | null;
  filters: Filters;
  hidden: string[];
  widths: Record<string, number>;
}

const DEFAULT_VIEW: View = { name: '표', kind: 'table' };

// 정렬, 필터, 숨긴 열, 열 폭은 보기 상태라 기기에만 저장한다
export class TableView {
  view = $state(0);
  sort = $state.raw<Sort | null>(null);
  filters = $state.raw<Filters>({});
  hidden = $state.raw<string[]>([]);
  widths = $state.raw<Record<string, number>>({});
  /** 펼쳐 보는 행. 저장하지 않는다 */
  openRow = $state<string | null>(null);

  readonly path: string;

  constructor(path: string) {
    this.path = path;
    const s = load<Partial<Saved> | null>(`view:${path}`, null) ?? {};
    this.view = s.view ?? 0;
    this.sort = s.sort ?? null;
    this.filters = s.filters ?? {};
    this.hidden = s.hidden ?? [];
    this.widths = s.widths ?? {};
  }

  views(doc: TableDoc): View[] {
    const v = doc.data?.views;
    return v && v.length > 0 ? v : [DEFAULT_VIEW];
  }

  current(doc: TableDoc): View {
    return this.views(doc)[this.view] ?? this.views(doc)[0] ?? DEFAULT_VIEW;
  }

  pick(i: number): void {
    this.view = i;
    this.store();
  }

  /** 오름차순, 내림차순, 원래 순서를 돈다 */
  cycleSort(key: string): void {
    if (this.sort?.key !== key) this.sort = { key, desc: false };
    else this.sort = this.sort.desc ? null : { key, desc: true };
    this.store();
  }

  setSort(sort: Sort | null): void {
    this.sort = sort;
    this.store();
  }

  setFilter(key: string, wanted: string[]): void {
    const { [key]: _, ...rest } = this.filters;
    this.filters = isActive(wanted) ? { ...rest, [key]: wanted } : rest;
    this.store();
  }

  toggleOption(key: string, option: string): void {
    const now = this.filters[key] ?? [];
    this.setFilter(key, now.includes(option) ? now.filter((o) => o !== option) : [...now, option]);
  }

  clearFilters(): void {
    this.filters = {};
    this.store();
  }

  toggleColumn(key: string): void {
    this.hidden = this.hidden.includes(key) ? this.hidden.filter((k) => k !== key) : [...this.hidden, key];
    this.store();
  }

  resize(key: string, width: number): void {
    this.widths = { ...this.widths, [key]: Math.round(Math.min(640, Math.max(72, width))) };
  }

  shown(columns: Column[]): Column[] {
    return columns.filter((c, i) => i === 0 || !this.hidden.includes(c.key));
  }

  activeFilters(columns: Column[]): number {
    return columns.filter((c) => isActive(this.filters[c.key])).length;
  }

  store(): void {
    const s: Saved = {
      view: this.view,
      sort: this.sort,
      filters: this.filters,
      hidden: this.hidden,
      widths: this.widths,
    };
    save(`view:${this.path}`, s);
  }
}

const views = new Map<string, TableView>();

export function tableView(path: string): TableView {
  let v = views.get(path);
  if (!v) views.set(path, (v = new TableView(path)));
  return v;
}
