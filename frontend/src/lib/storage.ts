// 저장소를 쓸 수 없는 환경(비공개 창 등)에서도 화면은 동작해야 한다
export function load<T>(key: string, fallback: T): T {
  try {
    const v = localStorage.getItem(key);
    return v === null ? fallback : (JSON.parse(v) as T);
  } catch {
    return fallback;
  }
}

export function save(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // 저장하지 못해도 지금 화면에는 그대로 반영된다
  }
}
