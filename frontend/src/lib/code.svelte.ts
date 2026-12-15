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

/** 강조 대신 그림으로 그리는 언어 */
export const DIAGRAM = 'mermaid';
const DRAWN: Record<string, string> = { [DIAGRAM]: 'Mermaid' };

export function langs(): string[] {
  return [...Object.keys(GRAMMARS), ...Object.keys(DRAWN)].sort();
}

export function langLabel(lang: string | undefined): string {
  if (lang === undefined) return PLAIN;
  if (Object.hasOwn(DRAWN, lang)) return DRAWN[lang] as string;
  return (Object.hasOwn(GRAMMARS, lang) && GRAMMARS[lang]?.label) || PLAIN;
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

type Mermaid = typeof import('mermaid').default;

/** 다이어그램 코드는 다이어그램 블럭이 화면에 있을 때만 불러온다 */
class DiagramLib {
  lib = $state.raw<Mermaid | null>(null);
  /** 그림의 색은 화면 테마를 따르므로 테마가 바뀌면 다시 그린다 */
  dark = $state(false);
  #loading = false;
  #seq = 0;
  /** mermaid 는 설정이 하나뿐이라 그리기를 하나씩 한다 */
  #queue: Promise<unknown> = Promise.resolve();

  load(): void {
    if (this.lib || this.#loading) return;
    this.#loading = true;
    const root = document.documentElement;
    const read = (): void => void (this.dark = root.dataset.theme === 'dark');
    read();
    new MutationObserver(read).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
    void import('mermaid')
      .then((m) => (this.lib = m.default))
      .catch(() => {
        // 읽지 못하면 원문으로 보이고 다음에 다시 불러 본다
        this.#loading = false;
      });
  }

  /** 그린 SVG. 읽지 못한 코드이거나 아직 불러오지 않았으면 null */
  draw(text: string): Promise<SVGSVGElement | null> {
    const lib = this.lib;
    if (!lib) return Promise.resolve(null);
    const dark = this.dark;
    const run = async (): Promise<SVGSVGElement | null> => {
      lib.initialize({
        startOnLoad: false,
        securityLevel: 'strict',
        suppressErrorRendering: true,
        theme: dark ? 'dark' : 'default',
        fontFamily: getComputedStyle(document.body).fontFamily,
      });
      const box = document.createElement('div');
      box.className = 'diagram-draft';
      document.body.append(box);
      const setAttribute = Element.prototype.setAttribute;
      // 그리는 동안 글자 폭을 재므로 style 속성을 CSP 가 막지 않는 CSSOM 으로 입힌다
      Element.prototype.setAttribute = function (this: Element, name: string, value: string): void {
        if (name.toLowerCase() === 'style' && (this instanceof HTMLElement || this instanceof SVGElement)) {
          this.style.cssText = value;
        } else setAttribute.call(this, name, value);
      };
      try {
        const { svg } = await lib.render(`diagram-${++this.#seq}`, text, box);
        return inertSvg(svg);
      } catch {
        return null;
      } finally {
        Element.prototype.setAttribute = setAttribute;
        box.remove();
      }
    };
    const out = this.#queue.then(run, run);
    this.#queue = out;
    return out;
  }
}

/**
 * CSP 가 문서 속 style 요소와 속성을 막으므로 mermaid 가 준 SVG 의 스타일을 떼어 둔다.
 * 떼어 낸 스타일은 붙일 때 CSSOM 으로 다시 입힌다(applySvgStyles).
 */
function inertSvg(markup: string): SVGSVGElement | null {
  const doc = new DOMParser().parseFromString(markup, 'text/html');
  const svg = doc.body.querySelector('svg');
  if (!svg) return null;
  const css = [...svg.querySelectorAll('style')].map((el) => {
    el.remove();
    return el.textContent ?? '';
  });
  for (const el of svg.querySelectorAll<SVGElement | HTMLElement>('[style]')) {
    el.dataset.css = el.getAttribute('style') ?? '';
    el.removeAttribute('style');
  }
  if (svg.hasAttribute('style')) {
    svg.dataset.css = svg.getAttribute('style') ?? '';
    svg.removeAttribute('style');
  }
  svg.dataset.sheet = css.join('\n');
  return document.importNode(svg, true);
}

/** inertSvg 가 떼어 둔 스타일을 그림이 놓인 그림자 뿌리에 입힌다 */
export function applySvgStyles(root: ShadowRoot, svg: SVGSVGElement): void {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(svg.dataset.sheet ?? '');
  root.adoptedStyleSheets = [sheet];
  for (const el of [svg, ...svg.querySelectorAll<SVGElement | HTMLElement>('[data-css]')]) {
    if (el.dataset.css === undefined) continue;
    el.style.cssText = el.dataset.css;
    delete el.dataset.css;
  }
  delete svg.dataset.sheet;
  // 좁은 화면에서도 글자를 읽을 수 있게 원래 크기의 60% 아래로는 줄이지 않고 가로로 스크롤한다
  const natural = parseFloat(svg.style.maxWidth);
  if (natural > 0) svg.style.minWidth = `${Math.round(natural * 0.6)}px`;
}

export const diagram = new DiagramLib();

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
