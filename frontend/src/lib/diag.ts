// 흰 화면을 겪었을 때 까닭을 좁히려고 화면의 오류와 다시 보일 때 걸린 시간을 서버 로그로 보낸다. 화면에는 내지 않는다.
// 다시 보일 때 앱 화면이 비었으면 새로 고친다

type Entry = Record<string, string | number | boolean>;

/** 한 번 연 동안 보내는 기록 */
const MAX = 40;
/** 한 번에 보내는 기록 */
const BATCH = 20;
/** 같은 오류를 보내는 수 */
const SAME = 3;
/** 이만큼(ms) 넘게 숨었다 보이면 걸린 시간을 남긴다 */
const LONG_HIDDEN = 60_000;
/** 그리기까지 이만큼(ms) 넘게 걸리면 숨은 시간과 상관없이 남긴다 */
const SLOW = 1000;
/** 다시 보인 뒤 끊김을 재는 시간(ms) */
const WATCH = 10_000;
/** 다시 보인 뒤 빈 화면을 보는 때(ms) */
const CHECK = 3000;
/** 이 시간(ms) 안에는 두 번까지만 새로 고친다 */
const RELOAD_WINDOW = 60_000;
const RELOADS = 2;

/** 숨은 때. 숨은 채 문서를 다시 읽었는지 알려고 탭의 저장소에 둔다 */
const HIDDEN_KEY = 'donote.diag.hidden';
const RELOAD_KEY = 'donote.diag.reloads';

export interface DiagHooks {
  /** 로그인을 확인하는 중이라 화면이 비어 있어도 된다 */
  loading: () => boolean;
  /** 보내지 못한 글이 있어 새로 고치면 잃는다 */
  dirty: () => boolean;
}

let queue: Entry[] = [];
let sent = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
const seen = new Map<string, number>();

function app(): string {
  if ('__TAURI_INTERNALS__' in window) return 'desktop';
  const standalone = (navigator as Navigator & { standalone?: boolean }).standalone === true || matchMedia('(display-mode: standalone)').matches;
  return standalone ? 'installed' : 'browser';
}

function cut(s: string, max: number): string {
  return s.length > max ? s.slice(0, max) : s;
}

function add(e: Entry, now = false): void {
  if (sent + queue.length >= MAX) return;
  queue.push({ ...e, app: app(), up: Math.round(performance.now() / 1000) });
  clearTimeout(timer);
  if (now || queue.length >= BATCH) flush();
  else timer = setTimeout(flush, 5000);
}

function flush(): void {
  clearTimeout(timer);
  while (queue.length > 0) {
    const entries = queue.splice(0, BATCH);
    sent += entries.length;
    // 화면을 닫는 중에도 가게 한다. 실패해도 화면에는 아무 일이 없다
    void fetch('/api/diag', { method: 'POST', credentials: 'same-origin', keepalive: true, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ entries }) }).catch(() => undefined);
  }
}

function error(kind: string, msg: string, where: string, stack: string): void {
  const key = `${kind} ${msg}`;
  const n = (seen.get(key) ?? 0) + 1;
  seen.set(key, n);
  if (n > SAME) return;
  add({ kind, msg: cut(msg, 300), where: cut(where, 120), stack: cut(stack.split('\n').slice(0, 4).join(' | '), 300), n });
}

function stackOf(v: unknown): string {
  return v instanceof Error ? (v.stack ?? '') : '';
}

function file(src: string): string {
  return src.split('/').pop() ?? '';
}

/** 앱 화면이 비었다. 뿌리가 비었거나 셸, 로그인, 연결 없음 화면이 없거나 크기가 없다 */
function blank(): boolean {
  const root = document.getElementById('app');
  if (!root || root.childElementCount === 0) return true;
  const shell = root.querySelector('.shell, main, form, .screen');
  if (!shell) return true;
  const r = shell.getBoundingClientRect();
  return r.width === 0 || r.height === 0;
}

function reloadsNow(): number[] {
  try {
    const list: unknown = JSON.parse(sessionStorage.getItem(RELOAD_KEY) ?? '[]');
    return Array.isArray(list) ? list.filter((t): t is number => typeof t === 'number' && Date.now() - t < RELOAD_WINDOW) : [];
  } catch {
    return [];
  }
}

function recover(hooks: DiagHooks, hidden: number): void {
  if (hooks.loading() || !blank()) return;
  const list = reloadsNow();
  const dirty = hooks.dirty();
  const reload = !dirty && list.length < RELOADS;
  add({ kind: 'blank', hidden, dirty, reload, nodes: document.getElementById('app')?.getElementsByTagName('*').length ?? 0 }, true);
  if (!reload) return;
  try {
    sessionStorage.setItem(RELOAD_KEY, JSON.stringify([...list, Date.now()]));
  } catch {
    // 막아 둘 수 없으면 새로 고치지 않는다
    return;
  }
  location.reload();
}

/** 다시 보인 뒤 처음 그리기까지와 끊김을 잰다. 다시 숨으면 그때까지의 값으로 닫는다 */
function measure(hidden: number): () => void {
  const start = performance.now();
  let paint = -1;
  let last = start;
  let maxGap = 0;
  let gaps = 0;
  let longs = 0;
  let longMax = 0;
  let observer: PerformanceObserver | undefined;
  try {
    observer = new PerformanceObserver((list) => {
      for (const e of list.getEntries()) {
        longs++;
        longMax = Math.max(longMax, e.duration);
      }
    });
    observer.observe({ type: 'longtask' });
  } catch {
    observer = undefined;
  }
  let raf = 0;
  let over = false;
  const frame = (): void => {
    const t = performance.now();
    if (paint < 0) paint = t - start;
    const gap = t - last;
    last = t;
    maxGap = Math.max(maxGap, gap);
    if (gap > 200) gaps++;
    if (t - start < WATCH) raf = requestAnimationFrame(frame);
    else done();
  };
  const done = (): void => {
    if (over) return;
    over = true;
    cancelAnimationFrame(raf);
    observer?.disconnect();
    const shown = performance.now() - start;
    // 그리기 전에 다시 숨었으면 paint 는 -1 이다. 잠깐 스친 것은 남기지 않는다
    if (paint < 0 ? shown < SLOW : hidden < LONG_HIDDEN && paint < SLOW) return;
    const mem = (performance as Performance & { memory?: { usedJSHeapSize: number } }).memory;
    add({
      kind: 'resume',
      hidden,
      paint: Math.round(paint),
      shown: Math.round(shown),
      maxGap: Math.round(maxGap),
      gaps,
      longs,
      longMax: Math.round(longMax),
      nodes: document.getElementsByTagName('*').length,
      ...(mem && { heapMb: Math.round(mem.usedJSHeapSize / 1048576) }),
    });
  };
  raf = requestAnimationFrame(frame);
  return done;
}

function ms(v: number | undefined): number {
  return v === undefined ? -1 : Math.round(v);
}

/**
 * 켠 뒤 시작 화면을 걷기까지의 구간을 남긴다. 모든 값은 이 문서가 열린 때부터의 ms 다.
 * hop 은 설치 앱이 옮겨 가기 전 문서가 쓴 ms(없으면 -1), sw 는 서비스 워커가 문서 요청을 받은 때,
 * doc 은 문서를 다 받은 때, css 와 cssCached 는 앱 스타일을 다 받은 때와 캐시에서 왔는지, head 는 head 의 작은 파일들을 다 받은 때,
 * fcp 는 처음 그린 때, main 은 앱 스크립트가 돈 때, shown 은 시작 화면을 걷은 때다
 */
export function reportStart(): void {
  if (document.visibilityState !== 'visible') return;
  const nav = performance.getEntriesByType('navigation')[0] as PerformanceNavigationTiming | undefined;
  const res = performance.getEntriesByType('resource') as PerformanceResourceTiming[];
  const css = res.find((r) => /\/assets\/index-[^/]*\.css$/.test(r.name));
  const head = res.filter((r) => /\/(launch|guard|theme|splash)\.(js|css)$/.test(r.name));
  const fcp = performance.getEntriesByName('first-contentful-paint')[0];
  const main = performance.getEntriesByName('donote-main')[0];
  const hop = (window as Window & { donoteHop?: number }).donoteHop;
  add({
    kind: 'start',
    hop: hop ?? -1,
    type: nav?.type ?? '',
    sw: ms(nav && nav.workerStart > 0 ? nav.workerStart : undefined),
    doc: ms(nav?.responseEnd),
    css: ms(css?.responseEnd),
    cssCached: css ? css.transferSize === 0 : false,
    head: head.length > 0 ? ms(Math.max(...head.map((r) => r.responseEnd))) : -1,
    fcp: ms(fcp?.startTime),
    main: ms(main?.startTime),
    shown: ms(performance.now()),
  }, true);
}

export function startDiag(hooks: DiagHooks): void {
  window.addEventListener('error', (e) => {
    if (!(e instanceof ErrorEvent) || !e.message) return;
    error('error', e.message, `${file(e.filename)}:${e.lineno}:${e.colno}`, stackOf(e.error));
  });
  window.addEventListener('unhandledrejection', (e) => {
    const r: unknown = e.reason;
    error('rejection', r instanceof Error ? `${r.name}: ${r.message}` : String(r), '', stackOf(r));
  });

  // 숨은 채 떠나지 않은 문서를 다시 읽었다. 숨은 동안 앱이 꺼졌다 다시 켜진 것이다
  try {
    const at = Number(sessionStorage.getItem(HIDDEN_KEY));
    if (at > 0) add({ kind: 'boot', hidden: Date.now() - at, reloads: reloadsNow().length });
    sessionStorage.removeItem(HIDDEN_KEY);
  } catch {
    // 탭의 저장소를 쓸 수 없으면 이 기록만 없다
  }

  let hiddenAt = 0;
  /** 다시 보인 뒤의 측정과 빈 화면 확인. 다시 숨으면 끝낸다 */
  let stop = (): void => undefined;
  /** 문서를 떠나는 중. 떠날 때는 pagehide 뒤에 숨음을 알린다 */
  let leaving = false;
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'hidden') {
      stop();
      hiddenAt = Date.now();
      try {
        if (!leaving) sessionStorage.setItem(HIDDEN_KEY, String(hiddenAt));
      } catch {
        // 위와 같다
      }
      flush();
      return;
    }
    try {
      sessionStorage.removeItem(HIDDEN_KEY);
    } catch {
      // 위와 같다
    }
    const hidden = hiddenAt > 0 ? Date.now() - hiddenAt : 0;
    const close = measure(hidden);
    const check = setTimeout(() => recover(hooks, hidden), CHECK);
    stop = () => {
      close();
      clearTimeout(check);
    };
  });
  // 문서를 떠날 때도 숨음을 알리므로 떠나는 것이면 표시를 지운다. 꺼져서 다시 읽은 것만 남는다
  window.addEventListener('pagehide', (e) => {
    if (!e.persisted) {
      leaving = true;
      try {
        sessionStorage.removeItem(HIDDEN_KEY);
      } catch {
        // 위와 같다
      }
    }
    flush();
  });
}
