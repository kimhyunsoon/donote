// 날짜는 `2026-12-01`, 시각은 `2026-12-01T13:00` 글자 그대로 다룬다.
// 모두 한국 시간이고 시간대가 없어서, 기기의 시간대를 타는 Date 로 읽지 않는다
export interface Month {
  y: number;
  m: number;
}

export const WEEKDAYS = ['일', '월', '화', '수', '목', '금', '토'];

const pad = (n: number, w = 2): string => String(n).padStart(w, '0');

export function dayOf(s: string): string {
  return s.slice(0, 10);
}

export function timeOf(s: string): string | null {
  return s.length > 10 ? s.slice(11, 16) : null;
}

function parts(day: string): { y: number; m: number; d: number } {
  return { y: Number(day.slice(0, 4)), m: Number(day.slice(5, 7)), d: Number(day.slice(8, 10)) };
}

function dayNumber(y: number, m: number, d: number): number {
  return Math.floor(Date.UTC(y, m - 1, d) / 86_400_000);
}

function fromNumber(n: number): string {
  const t = new Date(n * 86_400_000);
  return `${pad(t.getUTCFullYear(), 4)}-${pad(t.getUTCMonth() + 1)}-${pad(t.getUTCDate())}`;
}

export function addDays(day: string, n: number): string {
  const { y, m, d } = parts(day);
  return fromNumber(dayNumber(y, m, d) + n);
}

/** 0 은 일요일 */
export function weekdayOf(day: string): number {
  const { y, m, d } = parts(day);
  return (dayNumber(y, m, d) + 4) % 7;
}

export function monthOf(day: string): Month {
  const { y, m } = parts(day);
  return { y, m };
}

export function sameMonth(a: Month, b: Month): boolean {
  return a.y === b.y && a.m === b.m;
}

export function addMonths(v: Month, n: number): Month {
  const i = v.y * 12 + (v.m - 1) + n;
  return { y: Math.floor(i / 12), m: (i % 12) + 1 };
}

export function firstDay(v: Month): string {
  return `${pad(v.y, 4)}-${pad(v.m)}-01`;
}

/** 일요일부터 시작하는 달력 칸. 앞뒤 달의 날을 포함해 7의 배수다 */
export function monthGrid(v: Month): string[] {
  const first = firstDay(v);
  const start = addDays(first, -weekdayOf(first));
  const last = addDays(firstDay(addMonths(v, 1)), -1);
  const days: string[] = [];
  for (let d = start; d <= last || days.length % 7 !== 0; d = addDays(d, 1)) days.push(d);
  return days;
}

export function today(): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: 'Asia/Seoul' }).format(new Date());
}

export function dayNum(day: string): number {
  return parts(day).d;
}

export function dayLabel(day: string): string {
  const { m, d } = parts(day);
  return `${m}월 ${d}일 ${WEEKDAYS[weekdayOf(day)]}요일`;
}

export function monthLabel(v: Month): string {
  return `${v.y}년 ${v.m}월`;
}

/** 표의 칸에 보이는 날짜 */
export function dateLabel(s: string): string {
  const time = timeOf(s);
  const day = dayOf(s).replaceAll('-', '. ');
  return time ? `${day} ${time}` : day;
}

function shortDay(day: string): string {
  const { m, d } = parts(day);
  return `${m}월 ${d}일(${WEEKDAYS[weekdayOf(day)]})`;
}

/** 일정의 때 */
export function spanLabel(start: string, end: string | undefined): string {
  const a = [shortDay(dayOf(start)), timeOf(start)].filter(Boolean).join(' ');
  if (end === undefined || end === start) return a;
  const sameDay = dayOf(start) === dayOf(end);
  const b = [sameDay ? null : shortDay(dayOf(end)), timeOf(end)].filter(Boolean).join(' ');
  return `${a} ~ ${b}`;
}
