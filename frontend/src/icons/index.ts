import { matchOf } from '../lib/hangul';
import { ICON_TAGS } from './tags';
/** 페이지에 붙이는 아이콘. 이름이 문서에 저장된다 */
export const PAGE_ICONS = {
  lamp: '조명', island: '섬', plant: '식물', airplane: '비행기', coffee: '커피', 'cooking-pot': '냄비', camera: '사진기', 'music-notes': '음악',
  bicycle: '자전거', star: '별', moon: '달', mountains: '산', boat: '배', tree: '나무', gift: '선물', bed: '침대',
  house: '집', hammer: '망치', sun: '해', 'paint-brush': '붓', couch: '소파', heart: '하트', 'paw-print': '발자국', basket: '바구니',
  wallet: '지갑', 'book-open': '책', umbrella: '우산', car: '자동차', train: '기차', rocket: '로켓', globe: '지구', 'map-trifold': '지도',
  tent: '텐트', campfire: '모닥불', flower: '꽃', leaf: '잎', cactus: '선인장', cat: '고양이', dog: '강아지', bird: '새',
  fish: '물고기', butterfly: '나비', cake: '케이크', pizza: '피자', wine: '와인', 'fork-knife': '식사', orange: '오렌지', carrot: '당근',
  'ice-cream': '아이스크림', guitar: '기타', headphones: '헤드폰', 'film-slate': '영화', 'game-controller': '게임', palette: '팔레트', scissors: '가위', needle: '바늘',
  'pencil-line': '연필', notebook: '공책', 'graduation-cap': '학사모', flask: '플라스크', atom: '원자', barbell: '역기', basketball: '농구공', sneaker: '운동화',
  't-shirt': '티셔츠', handbag: '가방', crown: '왕관', diamond: '보석', key: '열쇠', lightbulb: '전구', clock: '시계', compass: '나침반',
  anchor: '닻', bridge: '다리', factory: '공장', storefront: '가게', bank: '은행', briefcase: '서류 가방', 'piggy-bank': '저금통', 'chart-line': '그래프',
  'first-aid-kit': '구급상자', stethoscope: '청진기', baby: '아기', buildings: '건물', 'cloud-rain': '비', snowflake: '눈', flame: '불', waves: '파도',
  robot: '로봇', 'puzzle-piece': '퍼즐', balloon: '풍선', confetti: '축하',
} as const;

const UI_ICONS = [
  'magnifying-glass', 'arrows-clockwise', 'text-t', 'text-h', 'text-h-one', 'text-h-two', 'text-h-three', 'check-square', 'list-bullets', 'list-numbers',
  'bell', 'bell-ringing', 'file', 'link', 'paperclip', 'image', 'user', 'at', 'gear', 'trash', 'table', 'calendar-blank', 'wifi-slash', 'file-pdf',
  'arrow-up', 'arrow-down', 'arrow-square-out', 'arrow-u-up-left', 'currency-krw', 'text-align-left', 'tag', 'sliders-horizontal', 'funnel',
  'sort-ascending', 'sort-descending', 'download-simple', 'eye', 'columns-plus-right', 'sign-out', 'plugs', 'rows', 'swatches',
  'x', 'plus', 'caret-left', 'caret-right', 'caret-down', 'check', 'dots-three',
  'sidebar-simple', 'note-pencil', 'sparkle', 'arrows-out-line-horizontal', 'arrows-in-line-horizontal', 'arrow-bend-up-right', 'pencil-simple', 'smiley', 'user-circle',
  'chats', 'arrow-clockwise', 'arrow-counter-clockwise',
] as const;

export type PageIcon = keyof typeof PAGE_ICONS;
export type IconName = PageIcon | (typeof UI_ICONS)[number];

const files = import.meta.glob<string>('./svg/*.svg', { eager: true, query: '?raw', import: 'default' });

export function svgOf(name: IconName): string {
  return files[`./svg/${name}.svg`] ?? '';
}

const pageNames = Object.keys(PAGE_ICONS) as PageIcon[];

/** 지금 것과 다른 아이콘 하나 */
export function randomIcon(current?: PageIcon): PageIcon {
  const rest = pageNames.filter((n) => n !== current);
  return rest[Math.floor(Math.random() * rest.length)] ?? 'notebook';
}

/** 이름, 보이는 이름, 태그에 이 말이 든 아이콘. 빈 말이면 모두 */
export function findIcons(query: string): PageIcon[] {
  const q = query.trim();
  if (q === '') return pageNames;
  const best = (n: PageIcon): number => {
    const all = [n, n.replace(/-/g, ' '), PAGE_ICONS[n], ...ICON_TAGS[n]].map((w) => matchOf(w, q)).filter((m) => m >= 0);
    return all.length === 0 ? -1 : Math.min(...all);
  };
  const scored = pageNames.map((n) => [n, best(n)] as const).filter(([, m]) => m >= 0);
  return [0, 1, 2].flatMap((rank) => scored.filter(([, m]) => m === rank).map(([n]) => n));
}
