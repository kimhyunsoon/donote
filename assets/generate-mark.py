#!/usr/bin/env python3
# 마크 생성기: 검은 블록 실루엣에 흰 윗면과 앞면을 얹고 앞면에 D 를 놓는다. 옆면은 검게 남는다
# 사용법: python3 generate-mark.py <출력폴더>
import math
import sys

INK, PAPER, LINE = '#111', '#fff', 8
FRONT = [(48, 58), (175, 47), (175, 171), (48, 182)]  # 앞면 (왼위부터 시계 방향)
DEPTH = (-29, -32)  # 앞면에서 뒤쪽으로 가는 깊이 (윗면이 옆면보다 두껍다)
BACK = [(x + DEPTH[0], y + DEPTH[1]) for x, y in FRONT]
LETTER = (
    'M0 0 H42 C72 0 88 16 88 42 C88 68 72 84 42 84 H0 V75 L11 72 V12 L0 9 Z '
    'M31 10 H39 C57 10 66 21 66 42 C66 63 57 74 39 74 H31 Z'
)


def toward(p, q, r):
    k = r / math.dist(p, q)
    return p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k


def rounded(pts, r):
    out = []
    for i, p in enumerate(pts):
        a = toward(p, pts[i - 1], r)
        b = toward(p, pts[(i + 1) % len(pts)], r)
        out.append(f'{"L" if i else "M"}{a[0]:.1f} {a[1]:.1f} Q{p[0]:.1f} {p[1]:.1f} {b[0]:.1f} {b[1]:.1f}')
    return ' '.join(out) + ' Z'


def inset(pts, widths):
    # 변마다 다른 폭으로 안쪽으로 민 다각형. widths[i] 는 pts[i] 에서 다음 점으로 가는 변
    lines = []
    for i, p in enumerate(pts):
        q = pts[(i + 1) % len(pts)]
        dx, dy = q[0] - p[0], q[1] - p[1]
        m = math.hypot(dx, dy)
        lines.append((p[0] - dy / m * widths[i], p[1] + dx / m * widths[i], dx, dy))
    out = []
    for i, (x2, y2, c, d) in enumerate(lines):
        x1, y1, a, b = lines[i - 1]
        t = ((x2 - x1) * d - (y2 - y1) * c) / (a * d - b * c)
        out.append((x1 + a * t, y1 + b * t))
    return out


silhouette = rounded([BACK[0], BACK[1], FRONT[1], FRONT[2], FRONT[3], BACK[3]], 9)
# 검은 옆면과 닿는 변에는 선을 두지 않는다. 선이 옆면과 합쳐져 옆면이 실제보다 커 보인다
top = rounded(inset([BACK[0], BACK[1], FRONT[1], FRONT[0]], [LINE, LINE, LINE / 2, 0]), 4)
front = rounded(inset(FRONT, [LINE / 2, LINE, LINE, 0]), 5)

with open(f'{sys.argv[1]}/donote-mark.svg', 'w') as f:
    f.write(
        '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">'
        f'<path fill="{INK}" d="{silhouette}"/>'
        f'<path fill="{PAPER}" d="{top}"/>'
        f'<path fill="{PAPER}" d="{front}"/>'
        f'<path fill="{INK}" fill-rule="evenodd" transform="matrix(0.96 -0.084 0 1 66 77)" d="{LETTER}"/>'
        '</svg>\n'
    )
