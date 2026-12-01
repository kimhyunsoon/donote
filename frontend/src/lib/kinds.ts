/** 구분 열의 값 하나. color 는 1 부터 COLORS 까지의 번호 */
export interface Kind {
  id: string;
  name: string;
  color: number;
}

export const COLORS = 12;

/** 같은 표에서 가장 적게 쓴 색 가운데 하나를 무작위로 고른다 */
export function pickColor(kinds: readonly Kind[]): number {
  const count = new Array<number>(COLORS + 1).fill(0);
  for (const k of kinds) count[k.color] = (count[k.color] ?? 0) + 1;
  const all = Array.from({ length: COLORS }, (_, i) => i + 1);
  const least = Math.min(...all.map((c) => count[c] ?? 0));
  const free = all.filter((c) => count[c] === least);
  return free[Math.floor(Math.random() * free.length)] ?? 1;
}
