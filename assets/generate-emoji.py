#!/usr/bin/env python3
"""페이지 아이콘과 글 속 아이콘으로 쓰는 이모지를 만든다.

  python3 assets/generate-emoji.py <@twemoji/svg 폴더> <emojibase-data 폴더> frontend

- <frontend>/public/emoji/<이름>.svg: Twemoji 그림(CC-BY 4.0)
- <frontend>/src/icons/emoji-names.ts: 이름과 글자. 화면이 그릴 때 쓴다
- <frontend>/src/icons/emoji-data.ts: 분류와 한국어, 영어 이름과 태그(emojibase, CLDR). 고를 때만 불러온다

이름은 Twemoji 파일 이름(코드 포인트를 '-' 로 이은 것)이고 문서에 그대로 저장된다.
피부색 변형, 구성 요소, 나라와 지역 깃발은 넣지 않는다.
"""

import json
import shutil
import sys
from pathlib import Path

# 문서 검사기가 받는 이름의 길이
MAX_NAME = 40
SKIP_GROUPS = {'component'}
SKIP_SUBGROUPS = {'country-flag', 'subdivision-flag'}
# 분류 표시에 쓰는 이모지
GROUP_ICONS = {
    'smileys-emotion': '1f600',
    'people-body': '1f44b',
    'animals-nature': '1f43b',
    'food-drink': '1f354',
    'travel-places': '1f697',
    'activities': '26bd',
    'objects': '1f4a1',
    'symbols': '2764',
    'flags': '1f3c1',
}


def main() -> None:
    svg, base, front = (Path(a) for a in sys.argv[1:4])
    ko = json.loads((base / 'ko/data.json').read_text())
    en = {e['hexcode']: e for e in json.loads((base / 'en/data.json').read_text())}
    meta = json.loads((base / 'ko/messages.json').read_text())
    groups = {g['order']: g for g in meta['groups']}
    subgroups = {s['order']: s['key'] for s in meta['subgroups']}

    out = []
    seen = set()
    for e in sorted(ko, key=lambda e: e.get('order', 1 << 30)):
        group = groups.get(e.get('group'))
        if group is None or group['key'] in SKIP_GROUPS or subgroups.get(e.get('subgroup')) in SKIP_SUBGROUPS:
            continue
        hexcode = e['hexcode'].lower()
        name = next((n for n in (hexcode, hexcode.replace('-fe0f', '')) if (svg / f'{n}.svg').exists()), None)
        if name is None or len(name) > MAX_NAME or name in seen:
            continue
        seen.add(name)
        english = en.get(e['hexcode'], {})
        words = [*e.get('tags', []), english.get('label', ''), *english.get('tags', [])]
        out.append((name, e['emoji'], group['key'], e['label'], '|'.join(w for w in words if w)))

    target = front / 'public/emoji'
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    for name, *_ in out:
        shutil.copyfile(svg / f'{name}.svg', target / f'{name}.svg')

    head = '// assets/generate-emoji.py 가 만든다. 고치지 않는다\n'
    names = '\n'.join(f'{n}\t{c}' for n, c, *_ in out)
    (front / 'src/icons/emoji-names.ts').write_text(f'{head}/** 이름과 글자. 한 줄에 하나 */\nexport const EMOJI_LIST = {json.dumps(names, ensure_ascii=False)};\n')

    order = [g['key'] for g in sorted(meta['groups'], key=lambda g: g['order']) if g['key'] not in SKIP_GROUPS]
    labels = {g['key']: g['message'] for g in meta['groups']}
    group_rows = [{'key': k, 'label': labels[k], 'icon': GROUP_ICONS[k]} for k in order]
    rows = [[n, order.index(g), label, words] for n, _, g, label, words in out]
    (front / 'src/icons/emoji-data.ts').write_text(
        f'{head}/** 분류. 고르는 창의 탭 */\nexport const GROUPS = {json.dumps(group_rows, ensure_ascii=False)};\n\n'
        f'/** [이름, 분류 번호, 한국어 이름, 찾는 말(|)] */\nexport const EMOJI: [string, number, string, string][] = {json.dumps(rows, ensure_ascii=False)};\n'
    )
    print(len(out), 'emoji')


main()
