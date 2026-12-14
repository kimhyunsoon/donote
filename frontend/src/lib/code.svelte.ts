import type { HLJSApi, LanguageFn } from 'highlight.js';

type Grammar = () => Promise<{ default: LanguageFn }>;

/** 강조하는 언어. 키는 문서에 저장하는 이름이다 */
const GRAMMARS: Record<string, { label: string; load: Grammar }> = {
  bash: { label: 'Bash', load: () => import('highlight.js/lib/languages/bash') },
  c: { label: 'C', load: () => import('highlight.js/lib/languages/c') },
  'c++': { label: 'C++', load: () => import('highlight.js/lib/languages/cpp') },
  css: { label: 'CSS', load: () => import('highlight.js/lib/languages/css') },
  docker: { label: 'Docker', load: () => import('highlight.js/lib/languages/dockerfile') },
  html: { label: 'HTML', load: () => import('highlight.js/lib/languages/xml') },
  java: { label: 'Java', load: () => import('highlight.js/lib/languages/java') },
  jsx: { label: 'JSX', load: () => import('highlight.js/lib/languages/javascript') },
  json: { label: 'JSON', load: () => import('highlight.js/lib/languages/json') },
  latex: { label: 'LaTeX', load: () => import('highlight.js/lib/languages/latex') },
  markdown: { label: 'Markdown', load: () => import('highlight.js/lib/languages/markdown') },
  php: { label: 'PHP', load: () => import('highlight.js/lib/languages/php') },
  powershell: { label: 'PowerShell', load: () => import('highlight.js/lib/languages/powershell') },
  python: { label: 'Python', load: () => import('highlight.js/lib/languages/python') },
  ruby: { label: 'Ruby', load: () => import('highlight.js/lib/languages/ruby') },
  rust: { label: 'Rust', load: () => import('highlight.js/lib/languages/rust') },
  scheme: { label: 'Scheme', load: () => import('highlight.js/lib/languages/scheme') },
  sql: { label: 'SQL', load: () => import('highlight.js/lib/languages/sql') },
  verilog: { label: 'Verilog', load: () => import('highlight.js/lib/languages/verilog') },
  xml: { label: 'XML', load: () => import('highlight.js/lib/languages/xml') },
  yaml: { label: 'YAML', load: () => import('highlight.js/lib/languages/yaml') },
};

/** 강조하지 않는 코드의 이름. 언어가 없거나 목록에 없는 언어다 */
export const PLAIN = 'Plain';

/** 저장할 수 있는 언어 이름 */
export function isLang(s: string): boolean {
  return /^[a-z0-9+#-]{1,20}$/.test(s);
}

export function langs(): string[] {
  return Object.keys(GRAMMARS);
}

export function langLabel(lang: string | undefined): string {
  return (lang !== undefined && Object.hasOwn(GRAMMARS, lang) && GRAMMARS[lang]?.label) || PLAIN;
}

/** 강조 코드는 코드 블럭이 화면에 있을 때만 불러온다 */
class Highlight {
  /** 불러온 언어 */
  ready = $state.raw<ReadonlySet<string>>(new Set());
  #core: Promise<HLJSApi> | null = null;
  #api: HLJSApi | null = null;
  #loading = new Set<string>();

  #load(lang: string): void {
    const g = Object.hasOwn(GRAMMARS, lang) ? GRAMMARS[lang] : undefined;
    if (!g || this.#loading.has(lang)) return;
    this.#loading.add(lang);
    this.#core ??= import('highlight.js/lib/core').then((m) => m.default);
    void Promise.all([this.#core, g.load()])
      .then(([api, grammar]) => {
        api.registerLanguage(lang, grammar.default);
        this.#api = api;
        this.ready = new Set([...this.ready, lang]);
      })
      .catch(() => {
        // 읽지 못하면 강조 없이 보이고 다음에 다시 불러 본다
        this.#loading.delete(lang);
        this.#core = null;
      });
  }

  /** 불러왔으면 true. 아직이면 불러오기 시작한다 */
  has(lang: string | undefined): boolean {
    if (lang === undefined || !Object.hasOwn(GRAMMARS, lang)) return false;
    if (this.ready.has(lang)) return true;
    this.#load(lang);
    return false;
  }

  /** 강조한 HTML. 글자는 모두 이스케이프되어 있다. 강조할 수 없으면 null */
  html(lang: string | undefined, text: string): string | null {
    if (!this.has(lang) || !this.#api || lang === undefined) return null;
    try {
      return this.#api.highlight(text, { language: lang, ignoreIllegals: true }).value;
    } catch {
      return null;
    }
  }
}

export const highlight = new Highlight();

/** 수식으로 보이는 언어 */
export const MATH = 'latex';

type Katex = typeof import('katex').default;

/** 수식 코드는 수식 블럭이 화면에 있을 때만 불러온다 */
class MathLib {
  lib = $state.raw<Katex | null>(null);
  #loading = false;

  load(): void {
    if (this.lib || this.#loading) return;
    this.#loading = true;
    void Promise.all([import('katex'), import('katex/dist/katex.min.css')])
      .then(([m]) => (this.lib = m.default))
      .catch(() => {
        // 읽지 못하면 원문으로 보이고 다음에 다시 불러 본다
        this.#loading = false;
      });
  }

  /** el 에 수식을 그린다. 읽지 못한 수식이면 false */
  draw(el: HTMLElement, text: string): boolean {
    if (!this.lib) return false;
    try {
      // 글자로 만든 HTML 대신 DOM 으로 그려 스타일 속성 없이 크기를 정한다
      this.lib.render(text, el, { displayMode: true, throwOnError: true, trust: false, strict: 'ignore', maxSize: 20, maxExpand: 500 });
      return true;
    } catch {
      el.replaceChildren();
      return false;
    }
  }
}

export const math = new MathLib();

/** 글자를 복사한다. 보안 연결이 아니면 고른 글로 복사한다 */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const area = document.createElement('textarea');
    area.value = text;
    area.setAttribute('readonly', '');
    area.style.cssText = 'position:fixed;top:0;left:0;opacity:0;';
    document.body.append(area);
    const was = document.activeElement;
    area.select();
    let done = false;
    try {
      done = document.execCommand('copy');
    } catch {
      done = false;
    }
    area.remove();
    if (was instanceof HTMLElement) was.focus({ preventScroll: true });
    return done;
  }
}
