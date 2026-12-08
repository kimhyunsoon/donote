import type { IconName } from '../icons';

export interface MenuItem {
  id: string;
  label: string;
  icon?: IconName;
  /** 구분 색. 이름이 꼬리표로 보인다 */
  color?: number;
  /** 아이콘 대신 보이는 이모지(페이지 아이콘). null 이면 빈 문서 모양 */
  emoji?: string | null;
  /** 아이콘 대신 보이는 그림의 주소 */
  image?: string;
  /** 오른쪽에 흐리게 보이는 글 */
  end?: string;
  /** 이름 아래 오른쪽에 흐리게 보이는 글. 이름이 길어도 이름과 섞여 줄바꿈되지 않는다 */
  under?: string;
  /** 오른쪽에 보이는 단축키 */
  key?: string;
  danger?: boolean;
  /** 지금 골라져 있는 것 */
  checked?: boolean;
  /** 이름 말고도 찾아지는 낱말 */
  words?: string[];
}

/** 이름의 앞부분부터 맞는 것, 그다음 가운데가 맞는 것. 영문은 대소문자를 가리지 않는다 */
export function filterItems(items: readonly MenuItem[], query: string): MenuItem[] {
  const q = query.trim().toLowerCase();
  if (q === '') return [...items];
  const names = (i: MenuItem): string[] => [i.label, ...(i.words ?? [])].map((n) => n.toLowerCase());
  const head = items.filter((i) => names(i).some((n) => n.startsWith(q)));
  return [...head, ...items.filter((i) => !head.includes(i) && names(i).some((n) => n.includes(q)))];
}
