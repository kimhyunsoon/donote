// 한글을 자모로 풀어 견준다. 치는 중인 글자('ㄱ', '각')로도 '가구' 를 찾게 한다

const CHO = 'ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ';
/** 받침을 다음 글자의 첫소리로 옮긴 모양. 겹받침은 앞은 남기고 뒤를 옮긴다 */
const JONG: Record<string, [string, string]> = {
  'ᆨ': ['', 'ᄀ'], 'ᆩ': ['', 'ᄁ'], 'ᆪ': ['ᆨ', 'ᄉ'], 'ᆫ': ['', 'ᄂ'], 'ᆬ': ['ᆫ', 'ᄌ'], 'ᆭ': ['ᆫ', 'ᄒ'], 'ᆮ': ['', 'ᄃ'], 'ᆯ': ['', 'ᄅ'],
  'ᆰ': ['ᆯ', 'ᄀ'], 'ᆱ': ['ᆯ', 'ᄆ'], 'ᆲ': ['ᆯ', 'ᄇ'], 'ᆳ': ['ᆯ', 'ᄉ'], 'ᆴ': ['ᆯ', 'ᄐ'], 'ᆵ': ['ᆯ', 'ᄑ'], 'ᆶ': ['ᆯ', 'ᄒ'], 'ᆷ': ['', 'ᄆ'],
  'ᆸ': ['', 'ᄇ'], 'ᆹ': ['ᆸ', 'ᄉ'], 'ᆺ': ['', 'ᄉ'], 'ᆻ': ['', 'ᄊ'], 'ᆼ': ['', 'ᄋ'], 'ᆽ': ['', 'ᄌ'], 'ᆾ': ['', 'ᄎ'], 'ᆿ': ['', 'ᄏ'],
  'ᇀ': ['', 'ᄐ'], 'ᇁ': ['', 'ᄑ'], 'ᇂ': ['', 'ᄒ'],
};

/** 자모로 푼 소문자. 홀로 쓴 자음은 첫소리로 본다 */
export function jamo(s: string): string {
  return [...s.toLowerCase()]
    .map((c) => {
      const i = CHO.indexOf(c);
      return i >= 0 ? String.fromCharCode(0x1100 + i) : c;
    })
    .join('')
    .normalize('NFD');
}

/** 찾는 말의 모양들. 끝 받침이 다음 글자의 첫소리일 수도 있다 */
export function forms(query: string): string[] {
  const q = jamo(query);
  const last = q.at(-1) ?? '';
  const moved = JONG[last];
  return moved ? [q, q.slice(0, -1) + moved[0] + moved[1]] : [q];
}

/** 작을수록 가깝다. 0 은 앞부터 같음, 1 은 끝 받침을 옮기면 앞부터 같음, 2 는 안에 있음, -1 은 없음 */
export function matchOf(word: string, query: string): number {
  const w = jamo(word);
  const [exact, moved] = forms(query);
  if (exact !== undefined && w.startsWith(exact)) return 0;
  if (moved !== undefined && w.startsWith(moved)) return 1;
  return forms(query).some((f) => w.includes(f)) ? 2 : -1;
}
