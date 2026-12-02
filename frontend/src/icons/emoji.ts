import { EMOJI_LIST } from './emoji-names';

// 페이지 아이콘과 글 속 아이콘은 Twemoji 그림이다. 이름은 코드 포인트를 '-' 로 이은 것이고 문서에 그대로 저장된다

const CHARS = new Map(EMOJI_LIST.split('\n').map((line) => line.split('\t') as [string, string]));
const NAMES = new Map([...CHARS].map(([name, char]) => [char, name]));

/** 예전 아이콘의 이름. 문서에 남아 있으면 비슷한 이모지로 보인다 */
const LEGACY: Record<string, string> = {
  lamp: '1fa94', island: '1f3dd', plant: '1fab4', airplane: '2708', coffee: '2615', 'cooking-pot': '1f372', camera: '1f4f7', 'music-notes': '1f3b6',
  bicycle: '1f6b2', star: '2b50', moon: '1f319', mountains: '26f0', boat: '26f5', tree: '1f333', gift: '1f381', bed: '1f6cf',
  house: '1f3e0', hammer: '1f528', sun: '2600', 'paint-brush': '1f58c', couch: '1f6cb', heart: '2764', 'paw-print': '1f43e', basket: '1f9fa',
  wallet: '1f45b', 'book-open': '1f4d6', umbrella: '2614', car: '1f697', train: '1f686', rocket: '1f680', globe: '1f30f', 'map-trifold': '1f5fa',
  tent: '26fa', campfire: '1f3d5', flower: '1f338', leaf: '1f343', cactus: '1f335', cat: '1f408', dog: '1f415', bird: '1f426',
  fish: '1f41f', butterfly: '1f98b', cake: '1f370', pizza: '1f355', wine: '1f377', 'fork-knife': '1f37d', orange: '1f34a', carrot: '1f955',
  'ice-cream': '1f366', guitar: '1f3b8', headphones: '1f3a7', 'film-slate': '1f3ac', 'game-controller': '1f3ae', palette: '1f3a8', scissors: '2702', needle: '1faa1',
  'pencil-line': '270f', notebook: '1f4d3', 'graduation-cap': '1f393', flask: '1f9ea', atom: '269b', barbell: '1f3cb', basketball: '1f3c0', sneaker: '1f45f',
  't-shirt': '1f455', handbag: '1f45c', crown: '1f451', diamond: '1f48e', key: '1f511', lightbulb: '1f4a1', clock: '23f0', compass: '1f9ed',
  anchor: '2693', bridge: '1f309', factory: '1f3ed', storefront: '1f3ea', bank: '1f3e6', briefcase: '1f4bc', 'piggy-bank': '1f4b0', 'chart-line': '1f4c8',
  'first-aid-kit': '1fa79', stethoscope: '1fa7a', baby: '1f476', buildings: '1f3e2', 'cloud-rain': '1f327', snowflake: '2744', flame: '1f525', waves: '1f30a',
  robot: '1f916', 'puzzle-piece': '1f9e9', balloon: '1f388', confetti: '1f389',
};

/** 새 페이지에 붙이는 이모지 */
export const POOL: readonly string[] = Object.values(LEGACY);

/** 저장된 이름이 가리키는 이모지. 모르는 이름이면 null */
export function emojiOf(name: string | null | undefined): string | null {
  if (!name) return null;
  if (CHARS.has(name)) return name;
  return Object.hasOwn(LEGACY, name) ? (LEGACY[name] as string) : null;
}

export function emojiUrl(name: string): string {
  return `/emoji/${name}.svg`;
}

/** 이모지의 글자. 복사하면 이것이 된다 */
export function emojiChar(name: string): string {
  return CHARS.get(name) ?? '';
}

/** 글자가 앱의 이모지면 그 이름 */
export function emojiNamed(char: string): string | null {
  return NAMES.get(char) ?? NAMES.get(char.replace(/️/g, '')) ?? NAMES.get(`${char}️`) ?? null;
}

/** 지금 것과 다른 이모지 하나 */
export function randomEmoji(current?: string | null): string {
  const rest = POOL.filter((n) => n !== current);
  return rest[Math.floor(Math.random() * rest.length)] ?? '1f4d3';
}
