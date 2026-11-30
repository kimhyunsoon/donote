import { ApiError, api } from '../lib/api';
import { monthGrid, monthOf, addMonths, today, dayOf, sameMonth, firstDay, type Month } from '../lib/dates';
import type { GatheredEvent } from '../lib/doc';
import { fromGathered, type CalEntry } from '../lib/events';

/** 달력 하나의 보던 달, 고른 날, 연 일정. 두 틀이 같은 것을 본다 */
export class CalState {
  month = $state.raw<Month>(monthOf(today()));
  day = $state(today());
  open = $state<string | null>(null);

  constructor(day?: string) {
    if (day) this.#to(day);
  }

  #to(day: string): void {
    this.day = day;
    this.month = monthOf(day);
  }

  pick(day: string): void {
    this.#to(day);
    this.open = null;
  }

  show(entry: CalEntry, day?: string): void {
    if (day) this.#to(day);
    this.open = entry.key;
  }

  move(n: number): void {
    this.month = addMonths(this.month, n);
    const now = today();
    this.day = sameMonth(monthOf(now), this.month) ? now : firstDay(this.month);
    this.open = null;
  }

  goToday(): void {
    this.pick(today());
  }
}

const states = new Map<string, CalState>();

/** 처음 열 때는 오늘 이후 가장 가까운 일정, 없으면 마지막 일정이 있는 날로 간다 */
export function calState(key: string, entries: CalEntry[]): CalState {
  let s = states.get(key);
  if (!s) {
    const now = today();
    const days = entries.map((e) => dayOf(e.start)).sort();
    const running = entries.some((e) => dayOf(e.start) <= now && dayOf(e.end ?? e.start) >= now);
    const start = running ? now : (days.find((d) => d >= now) ?? days.at(-1));
    states.set(key, (s = new CalState(start)));
  }
  return s;
}

// 캘린더 전체: 모든 일정 문서와 표의 날짜
class Calendar {
  readonly cal = new CalState();
  entries = $state.raw<CalEntry[]>([]);
  state = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  error = $state('');
  #range = '';

  async load(force = false): Promise<void> {
    const grid = monthGrid(this.cal.month);
    const range = `from=${grid[0]}&to=${grid.at(-1)}`;
    if (range === this.#range && this.state === 'ready' && !force) return;
    this.#range = range;
    if (this.state !== 'ready') this.state = 'loading';
    try {
      const res = await api<{ events: GatheredEvent[] }>(`/api/events?${range}`);
      if (this.#range !== range) return;
      this.entries = fromGathered(res.events);
      this.state = 'ready';
    } catch (e) {
      if (this.#range !== range) return;
      this.error = e instanceof ApiError ? e.message : '일정을 불러오지 못했어요';
      this.state = 'error';
    }
  }

  clear(): void {
    this.entries = [];
    this.state = 'idle';
    this.#range = '';
    states.clear();
  }
}

export const calendar = new Calendar();
