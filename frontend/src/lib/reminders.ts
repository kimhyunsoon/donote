import { addDays, addMinutes, dayOf, weekdayOf } from './dates';

export interface ReminderChoice {
  id: string;
  label: string;
  at: string;
}

/** 자주 쓰는 때. 이미 지난 것은 빼고 준다 */
export function reminderChoices(now: string): ReminderChoice[] {
  const today = dayOf(now);
  const monday = addDays(today, (8 - weekdayOf(today)) % 7 || 7);
  return [
    { id: '30m', label: '30분 뒤', at: addMinutes(now, 30) },
    { id: '1h', label: '1시간 뒤', at: addMinutes(now, 60) },
    { id: 'evening', label: '오늘 저녁', at: `${today}T18:00` },
    { id: 'morning', label: '내일 아침', at: `${addDays(today, 1)}T09:00` },
    { id: 'monday', label: '다음 주 월요일', at: `${monday}T09:00` },
  ].filter((c) => c.at > now);
}
