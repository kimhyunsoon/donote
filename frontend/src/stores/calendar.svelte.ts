import { ApiError, api } from '../lib/api';
import { monthGrid, monthOf, addMonths, today, dayOf, sameMonth, firstDay, type Month } from '../lib/dates';
import type { GatheredEvent } from '../lib/doc';
import { withEvent, type Edit } from '../lib/edits';
import { fromGathered, type CalEntry } from '../lib/events';
import { pending } from './pending.svelte';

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

function applyTo(entries: CalEntry[], edit: Edit): CalEntry[] {
  if (edit.kind !== 'event') return entries;
  return entries.map((e) => (e.path === edit.path && e.id === edit.eventId ? withEvent(e, edit) : e));
}

// 캘린더 전체: 모든 일정 문서와 표의 날짜
class Calendar {
  readonly cal = new CalState();
  /** 서버에서 받은 일정 */
  #base = $state.raw<CalEntry[]>([]);
  /** 화면에 보일 일정. 아직 저장 중인 수정을 얹었다 */
  readonly entries = $derived(pending.list.reduce(applyTo, this.#base));
  state = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
  error = $state('');
  #range = '';
  #seq = 0;

  async load(force = false): Promise<void> {
    const grid = monthGrid(this.cal.month);
    const range = `from=${grid[0]}&to=${grid.at(-1)}`;
    if (range === this.#range && this.state === 'ready' && !force) return;
    this.#range = range;
    if (this.state !== 'ready') this.state = 'loading';
    const seq = ++this.#seq;
    try {
      const res = await api<{ events: GatheredEvent[] }>(`/api/events?${range}`);
      // 먼저 떠난 요청이 늦게 오면 버린다
      if (seq !== this.#seq) return;
      this.#base = fromGathered(res.events);
      this.state = 'ready';
    } catch (e) {
      if (seq !== this.#seq) return;
      this.error = e instanceof ApiError ? e.message : '일정을 불러오지 못했어요';
      this.state = 'error';
    }
  }

  /** 수정이 저장되었다. 같은 문서의 일정은 새 해시로 이어 간다 */
  settle(edit: Edit, sent: string, rev: string): void {
    if (this.state === 'idle' || rev === '') return;
    const same = (e: CalEntry): boolean => e.path === edit.path && e.rev === sent;
    if (!this.#base.some(same)) return;
    this.#base = applyTo(this.#base, edit).map((e) => (same(e) ? { ...e, rev } : e));
  }

  clear(): void {
    this.#seq += 1;
    this.#base = [];
    this.state = 'idle';
    this.#range = '';
    states.clear();
  }
}

export const calendar = new Calendar();
