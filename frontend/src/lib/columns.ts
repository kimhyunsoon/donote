import type { IconName } from '../icons';

export type ColumnType = 'content' | 'money' | 'check' | 'datetime' | 'kind';

interface TypeInfo {
  label: string;
  icon: IconName;
  /** 오름차순과 내림차순의 이름 */
  sort: [string, string];
  filter: boolean;
}

export const COLUMN_TYPES: Record<ColumnType, TypeInfo> = {
  content: { label: '내용', icon: 'text-align-left', sort: ['가나다 순으로', '가나다 거꾸로'], filter: false },
  money: { label: '금액', icon: 'currency-krw', sort: ['작은 순으로', '큰 순으로'], filter: false },
  check: { label: '상태', icon: 'check-square', sort: ['안 한 것부터', '한 것부터'], filter: true },
  datetime: { label: '일시', icon: 'calendar-blank', sort: ['이른 순으로', '늦은 순으로'], filter: false },
  kind: { label: '구분', icon: 'tag', sort: ['목록 순으로', '목록 거꾸로'], filter: true },
};

/** 새 열의 이름. 같은 이름이 있으면 일시2, 일시3 으로 이어 간다 */
export function autoName(type: ColumnType, used: readonly string[]): string {
  const base = COLUMN_TYPES[type].label;
  let name = base;
  for (let n = 2; used.includes(name); n += 1) name = `${base}${n}`;
  return name;
}
