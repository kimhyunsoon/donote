// 관계도의 점 놓기. 이어진 것은 당기고 나머지는 밀어내며, 같은 자료와 폭이면 늘 같은 그림이 된다
import type { GraphLink } from '../../lib/pensieve';

export interface Spot {
  x: number;
  y: number;
}

export interface Layout {
  width: number;
  height: number;
  spots: Map<string, Spot>;
}

/** 점 하나가 차지하는 넓이(px^2). 폭이 좁으면 그만큼 세로로 길어진다 */
const ROOM = 7600;
const STEPS = 500;
const EDGE = 26;
/** 이은 선의 알맞은 길이 */
const REACH = 58;

/** 이름표 두 개가 위아래로 떨어질 거리 */
const LABEL = 24;

/** hubs 는 이름을 달고 서는 점(프로젝트)과 이름의 폭(px). 서로 더 멀리 밀고 이름이 겹치지 않게 한다 */
export function arrange(ids: readonly string[], links: readonly GraphLink[], hubs: ReadonlyMap<string, number>, width: number): Layout {
  const height = Math.max(320, Math.round((ids.length * ROOM) / width));
  const index = new Map(ids.map((id, i) => [id, i]));
  const pairs = links.flatMap((l) => {
    const a = index.get(l.from);
    const b = index.get(l.to);
    return a === undefined || b === undefined || a === b ? [] : [[a, b] as const];
  });
  // 황금각 나선으로 고르게 흩어 시작한다
  const spots: Spot[] = ids.map((_, i) => {
    const r = Math.sqrt((i + 0.5) / ids.length);
    const t = i * 2.399963;
    return { x: width / 2 + (width / 2 - EDGE) * r * Math.cos(t), y: height / 2 + (height / 2 - EDGE) * r * Math.sin(t) };
  });
  const hub = ids.map((id) => hubs.get(id) ?? 0);
  for (let step = 0; step < STEPS; step++) {
    const most = 18 * (1 - step / STEPS) + 0.4;
    const push: Spot[] = spots.map((s) => ({ x: (width / 2 - s.x) * 0.008, y: (height / 2 - s.y) * 0.008 }));
    for (let i = 0; i < spots.length; i++) {
      for (let j = i + 1; j < spots.length; j++) {
        const dx = spots[i]!.x - spots[j]!.x || 0.1;
        const dy = spots[i]!.y - spots[j]!.y || 0.1;
        const d2 = Math.max(dx * dx + dy * dy, 25);
        const force = (hub[i] && hub[j] ? 16000 : 2600) / d2 / Math.sqrt(d2);
        push[i]!.x += dx * force;
        push[i]!.y += dy * force;
        push[j]!.x -= dx * force;
        push[j]!.y -= dy * force;
        if (hub[i] && hub[j] && Math.abs(dy) < LABEL && Math.abs(dx) < (hub[i]! + hub[j]!) / 2 + 8) {
          const apart = (dy < 0 ? -1 : 1) * (LABEL - Math.abs(dy));
          push[i]!.y += apart;
          push[j]!.y -= apart;
        }
      }
    }
    for (const [a, b] of pairs) {
      const dx = spots[b]!.x - spots[a]!.x;
      const dy = spots[b]!.y - spots[a]!.y;
      const d = Math.max(Math.hypot(dx, dy), 1);
      const force = ((d - REACH) / d) * 0.14;
      push[a]!.x += dx * force;
      push[a]!.y += dy * force;
      push[b]!.x -= dx * force;
      push[b]!.y -= dy * force;
    }
    spots.forEach((s, i) => {
      const p = push[i]!;
      const cut = Math.min(1, most / Math.max(Math.hypot(p.x, p.y), 0.01));
      // 이름이 잘리지 않게 프로젝트는 가장자리에서 더 떨어뜨린다
      const side = Math.min(Math.max(EDGE, hub[i]! / 2 + 4), width / 3);
      s.x = Math.min(width - side, Math.max(side, s.x + p.x * cut));
      s.y = Math.min(height - EDGE - 14, Math.max(EDGE, s.y + p.y * cut));
    });
  }
  // 위아래의 빈 자리를 잘라 낸다
  const top = Math.min(...spots.map((s) => s.y)) - EDGE;
  const bottom = Math.max(...spots.map((s) => s.y)) + EDGE + 14;
  for (const s of spots) s.y -= top;
  return { width, height: bottom - top, spots: new Map(ids.map((id, i) => [id, spots[i]!])) };
}
