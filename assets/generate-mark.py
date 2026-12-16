#!/usr/bin/env python3
# 마크 생성기: 펜으로 휘갈겨 쓴 서명 같은 한 획(오르내리며 두 번 솟고 끝이 살짝 들린다)
# 48 격자, 선 굵기 6, 끝은 둥글게. 웹 아이콘과 파비콘, 화면 안 로고를 한 번에 만든다
# 사용법: python3 assets/generate-mark.py   (저장소 어디서든, rsvg-convert 와 Pillow 필요)
import io
import os
import subprocess

from PIL import Image

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
INK = '#111111'
PAPER = '#ffffff'
STROKE = 6
D = ('M6,33 C12,33 15,11 21,12 C26,13 18,34 23,35 C28,36 29,19 34,19 '
     'C38.5,19 36,31 40,31 C41.5,31 42,30 42,29')
# 획 끝의 둥근 머리까지 넣은 실제 그림 범위(x, y, 너비, 높이)
BOX = (3, 8.96, 42, 29.09)
# 화면 안 로고의 틀: 마크의 긴 변이 틀의 약 70% 를 차지하도록 둘레에 여백을 둔다.
# 여백이 없으면 한 획이 틀 끝까지 닿아 같은 높이의 다른 아이콘보다 크게 보인다
FRAME = 58


def stroke(color, extra=''):
    return (f'<path d="{D}" fill="none" stroke="{color}" stroke-width="{STROKE}" '
            f'stroke-linecap="round" stroke-linejoin="round"{extra}/>')


def mark(color):
    x, y, w, h = BOX
    fx, fy = x + w / 2 - FRAME / 2, y + h / 2 - FRAME / 2
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{FRAME}" height="{FRAME}" '
            f'viewBox="{fx:g} {fy:g} {FRAME} {FRAME}">{stroke(color)}</svg>\n')


def placed(size, long, bg, rx=0, edge=None):
    # 정사각 틀 가운데에 마크의 긴 변을 long 으로 놓는다. edge 는 틀 둘레 선 (색, 굵기)
    x, y, w, h = BOX
    k = long / max(w, h)
    ox, oy = (size - w * k) / 2 - x * k, (size - h * k) / 2 - y * k
    frame = f'<rect width="{size}" height="{size}" rx="{rx}" fill="{bg}"/>' if bg else ''
    if edge:
        color, width = edge
        frame += (f'<rect x="{width / 2:g}" y="{width / 2:g}" width="{size - width:g}" height="{size - width:g}" '
                  f'rx="{rx - width / 2:g}" fill="none" stroke="{color}" stroke-width="{width:g}"/>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 {size} {size}">'
            f'{frame}<g transform="translate({ox:.2f} {oy:.2f}) scale({k:.4f})">{stroke(INK)}</g></svg>\n')


def png(svg, size, alpha=True):
    out = subprocess.run(['rsvg-convert', '-w', str(size), '-h', str(size)],
                         input=svg.encode(), capture_output=True, check=True).stdout
    im = Image.open(io.BytesIO(out))
    return im.convert('RGBA' if alpha else 'RGB')


def write(rel, text):
    with open(os.path.join(ROOT, rel), 'w') as f:
        f.write(text)


# 홈 화면 아이콘: 흰 바탕을 꽉 채우고 iOS 와 안드로이드가 모서리를 깎는다
icon = placed(512, 300, PAPER)
# maskable 은 가운데 80% 원 안에 들어가야 잘리지 않는다
maskable = placed(512, 230, PAPER)
# 파비콘: 어두운 탭에서도 보이도록 흰 둥근 판 위에 놓는다
favicon = placed(32, 21, PAPER, rx=7)
# 데스크톱 앱(작업 표시줄, 트레이, 바탕 화면, 시작 메뉴): iOS 처럼 모서리가 둥근 흰 판에 검은 마크.
# 윈도우는 아이콘 모양을 깎지 않으므로 틀을 그림에 넣는다. 흰 작업 표시줄에서도 판 가장자리가 보이게 옅은 선을 두른다
desktop = placed(512, 320, PAPER, rx=114.5, edge=('#d4d4d4', 10))

write('assets/donote-mark.svg', mark(INK))
write('assets/icon.svg', icon)
# README 제목 옆 아이콘: 데스크톱 앱과 같은 둥근 판
write('assets/readme/icon.svg', desktop)
write('assets/icon-maskable.svg', maskable)
write('assets/donote-favicon.svg', favicon)
write('desktop/icons/source.svg', desktop)
# 리눅스 앱: 사용자의 트레이와 실행기가 늘 어두워서 판 없이 흰 마크만 둔다. 둘레에 조금 여백을 둔다
write('desktop/icons/source-linux.svg', placed(512, 320, None).replace(INK, PAPER))
# 트레이는 칸이 작아 같은 여백이면 작아 보이므로 마크를 더 크게 둔다
write('desktop/icons/source-linux-tray.svg', placed(512, 410, None).replace(INK, PAPER))
write('frontend/public/logo-mark.svg', mark(INK))
# 화면 안 로고는 글자색을 따른다
write('frontend/src/icons/logo/mark.svg', mark('currentColor'))

for size in (180, 192, 512):
    png(icon, size, alpha=False).save(os.path.join(ROOT, f'frontend/public/icons/icon-{size}.png'))
png(maskable, 512, alpha=False).save(os.path.join(ROOT, 'frontend/public/icons/icon-512-maskable.png'))
png(favicon, 48).save(os.path.join(ROOT, 'frontend/public/favicon.png'))
ico = [png(favicon, s) for s in (16, 32, 48)]
ico[2].save(os.path.join(ROOT, 'frontend/public/favicon.ico'), sizes=[(16, 16), (32, 32), (48, 48)],
            append_images=ico[:2])
print('ok')
