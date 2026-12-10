<script lang="ts">
  import { BLOCK_ITEMS, REQUEST_ITEMS } from '../lib/block-menu';
  import type { ColumnType } from '../lib/columns';
  import { dateLabel } from '../lib/dates';
  import Line from '../edit/Line.svelte';
  import CodeFrame from '../parts/CodeFrame.svelte';
  import CodeView from '../parts/CodeView.svelte';
  import { COLORS, type Kind } from '../lib/kinds';
  import { filterItems } from '../lib/menu';
  import type { Piece } from '../lib/page';
  import { textOf } from '../lib/pieces';
  import { applyTheme, currentTheme } from '../lib/theme';
  import { confirm } from '../stores/confirm.svelte';
  import { toast } from '../stores/toast.svelte';
  import AnswerCard from '../ui/AnswerCard.svelte';
  import BlockMenu from '../ui/BlockMenu.svelte';
  import Breadcrumb, { type Crumb } from '../ui/Breadcrumb.svelte';
  import Button from '../ui/Button.svelte';
  import CheckBox from '../ui/CheckBox.svelte';
  import ColumnMenu from '../ui/ColumnMenu.svelte';
  import ColumnTypeMenu from '../ui/ColumnTypeMenu.svelte';
  import Confirm from '../ui/Confirm.svelte';
  import ConfirmBody from '../ui/ConfirmBody.svelte';
  import ConflictChoice from '../ui/ConflictChoice.svelte';
  import DateTimePicker from '../ui/DateTimePicker.svelte';
  import Dock, { type DockId } from '../ui/Dock.svelte';
  import Emoji from '../ui/Emoji.svelte';
  import Icon from '../ui/Icon.svelte';
  import IconPicker from '../ui/IconPicker.svelte';
  import KindEditor from '../ui/KindEditor.svelte';
  import LoginForm from '../ui/LoginForm.svelte';
  import Logo from '../ui/Logo.svelte';
  import Menu from '../ui/Menu.svelte';
  import MonthPicker from '../ui/MonthPicker.svelte';
  import NoticeList, { type PageNotice } from '../ui/NoticeList.svelte';
  import Offline from '../ui/Offline.svelte';
  import Popover from '../ui/Popover.svelte';
  import ProgressCard from '../ui/ProgressCard.svelte';
  import PromptBar from '../ui/PromptBar.svelte';
  import ReminderMenu from '../ui/ReminderMenu.svelte';
  import RequestBox from '../ui/RequestBox.svelte';
  import Segmented from '../ui/Segmented.svelte';
  import SettingsView from '../ui/SettingsView.svelte';
  import Tag from '../ui/Tag.svelte';
  import TextField from '../ui/TextField.svelte';
  import Toast from '../ui/Toast.svelte';
  import ToastBody from '../ui/ToastBody.svelte';
  import Toggle from '../ui/Toggle.svelte';
  import Photo from './Photo.svelte';

  const NOW = '2026-12-01T09:20';
  const CRUMBS: Crumb[] = [
    { label: '홈', href: '#/' },
    { label: '집', href: '#/', emoji: '1f3e0' },
    { label: '작업실 새로 꾸미기', emoji: '1fa94' },
  ];
  const LONG: Crumb[] = [
    { label: '홈', href: '#/' },
    { label: '집과 작업실에 관한 모든 것', href: '#/', emoji: '1f3e0' },
    { label: '창가 쪽을 비우고 새로 꾸미는 작업실 계획', emoji: '1fa94' },
  ];
  const COLOR_NAMES = ['조명', '목재', '정리', '페인트', '철물', '공구', '원단', '식물', '벽돌', '타일', '소품', '전기'];
  const WEEK = ['일', '월', '화', '수', '목', '금', '토'];

  let kitName = $state('수진');
  let theme = $state(currentTheme());
  let view = $state('table');
  let checked = $state(true);
  let other = $state(false);
  let on = $state(true);
  let query = $state('');
  let slash = $state('');
  let icon = $state('1fa94');
  let dock = $state<DockId>('search');
  let picked = $state('2026-12-01');
  let stamp = $state('2026-12-01T14:00');
  let remind = $state('');
  let column = $state('일시2');
  let colType = $state<ColumnType>('datetime');
  let push = $state(true);
  let ask = $state.raw<Piece[]>([]);
  let last = $state('');
  let codeLine = $state.raw<Piece[]>(['fn main() {\n    println!("선반 {}", 2);\n}']);
  let breaks = $state(0);
  let line = $state.raw<Piece[]>(['기본은 텍스트. ', { user: 1 }, ' 을 부를 수 있다.']);
  let enters = $state(0);
  let typed = $state('');
  let count = 0;
  let kinds = $state.raw<Kind[]>([
    { id: 'k1', name: '조명', color: 1 },
    { id: 'k2', name: '목재', color: 2 },
    { id: 'k3', name: '정리', color: 3 },
  ]);
  let notices = $state.raw<PageNotice[]>([
    { id: 1, type: 'mention', by: '수진', title: '작업실 새로 꾸미기', text: '목재는 @민호 이 고른 물푸레나무로.', at: '2026-12-01T09:18', read: false },
    { id: 2, type: 'remind', by: null, title: '제주 답사', text: '배편 확인', at: '2026-12-01T09:00', read: false },
    { id: 3, type: 'remind', by: null, title: '가계 정리', text: '관리비 내기', at: '2026-11-30T18:00', read: true },
  ]);

  let anchor: HTMLButtonElement | undefined = $state();
  let dateAnchor: HTMLButtonElement | undefined = $state();
  let remindAnchor: HTMLButtonElement | undefined = $state();
  let open = $state<'block' | 'date' | 'remind' | null>(null);
  let slashMenu: Menu | undefined = $state();

  function say(text: string): void {
    last = text;
    toast.show(text, 2500);
  }

  async function removeColumn(): Promise<void> {
    const yes = await confirm.ask({ title: '이 열을 지울까요?', detail: '구매 표의 금액 12개가 함께 지워져요.', action: '지우기', danger: true });
    say(yes ? '열을 지웠어요.' : '그대로 두었어요.');
  }

  async function removeKind(k: Kind): Promise<void> {
    if (await confirm.ask({ title: `${k.name} 을 지울까요?`, detail: '이 구분을 쓰던 칸은 비워져요.', action: '지우기', danger: true })) kinds = kinds.filter((x) => x.id !== k.id);
  }
</script>

<div class="scroll" data-last={last}>
  <div class="bar">
    <Logo size={26} />
    <span class="grow"></span>
    <Segmented
      label="화면"
      options={[{ value: 'light', label: '라이트' }, { value: 'dark', label: '다크' }]}
      value={theme}
      onchange={(t) => applyTheme((theme = t))}
    />
  </div>

  <div class="kit">
    <section>
      <h2 class="lab">로고, 글자, 색</h2>
      <Logo size={36} />
      <div class="disp big">쓰고 엮는 자리</div>
      <p class="body">본문은 편하게 읽히고 숫자 1,284,000 은 줄이 맞는다.</p>
      <div class="sw"><i class="panel"></i><i class="raise"></i><i class="acc"></i><i class="g1"></i><i class="g2"></i><i class="g3"></i><i class="g4"></i></div>
    </section>

    <section>
      <h2 class="lab">버튼, 입력, 경로</h2>
      <Breadcrumb items={CRUMBS} />
      <div class="row wrap">
        <Button variant="primary">처리하기</Button><Button>취소</Button><Button variant="danger">지우기</Button><Button variant="ghost">더 보기</Button>
      </div>
      <div class="row gap">
        <Segmented round label="보기" options={[{ value: 'table', label: '표' }, { value: 'cal', label: '캘린더' }]} value={view} onchange={(v) => (view = v)} />
        <CheckBox label="보기 1" {checked} onchange={(v) => (checked = v)} /><CheckBox label="보기 2" checked={other} onchange={(v) => (other = v)} />
        <Toggle label="켜기" checked={on} onchange={(v) => (on = v)} />
      </div>
      <TextField label="페이지와 내용 찾기" icon="magnifying-glass" hint="Ctrl K" type="search" bind:value={query} />
      <div class="gap"><Breadcrumb items={LONG} /></div>
    </section>

    <section>
      <h2 class="lab">페이지 아이콘, 랜덤으로 바꾸기</h2>
      <div class="frame"><IconPicker value={icon} onpick={(i) => (icon = i)} /></div>
    </section>

    <section class="w3">
      <h2 class="lab">구분 색 12개</h2>
      <div class="colors">
        {#each { length: COLORS }, i (i)}
          <div class="color"><span class="tile g{i + 1}"><Emoji of="1fa94" /></span><Tag kind={{ name: COLOR_NAMES[i] ?? '', color: i + 1 }} /><span class="ev g{i + 1}">{COLOR_NAMES[i]}</span></div>
        {/each}
      </div>
    </section>

    <section>
      <h2 class="lab">블럭</h2>
      <div class="blocks">
        <div class="blk h1 disp"><span class="grip"></span>큰 제목</div>
        <div class="blk h2 disp">중간 제목</div>
        <div class="blk h3 disp">작은 제목</div>
        <div class="blk">기본은 텍스트. <span class="men">@수진</span> 을 부를 수 있다.</div>
        <div class="blk line"><CheckBox label="체크박스" {checked} onchange={(v) => (checked = v)} /><span class:off={checked}>체크박스</span></div>
        <div class="blk">1. 번호 목록</div>
        <div class="blk">- 점 목록</div>
        <div class="blk line"><Icon name="bell-ringing" /><span class="num">{dateLabel('2026-12-01T14:00')}</span></div>
        <div class="blk line"><Emoji of="1f3dd" /><span class="pageref">제주 답사</span></div>
        <div class="blk"><span class="chip"><Icon name="file-pdf" />견적서.pdf<span class="sub">1.2MB</span></span></div>
        <div class="blk"><CodeView block={{ id: 'b_k1', rev: '', t: 'code', lang: 'python', c: ['def area(w, h):\n    # 넓이\n    return w * h  # 아주 긴 줄은 블럭 안에서 가로로 스크롤한다. 아주 긴 줄은 블럭 안에서 가로로 스크롤한다.'] }} /></div>
        <div class="blk"><CodeView block={{ id: 'b_k2', rev: '', t: 'code', lang: 'mermaid', c: ['graph TD\n  A --> B'] }} /></div>
      </div>
    </section>

    <section class="new">
      <h2 class="lab">글 칸 (엔터와 넣은 글자를 아래에 적는다)</h2>
      <div class="frame" id="line">
        <Line
          page={{ pages: {}, files: {}, users: { 1: '수진' } }}
          pieces={line}
          breaks
          label="글"
          placeholder="글을 쓰는 자리"
          onchange={(p) => (line = p)}
          onenter={() => (enters += 1)}
          ontyped={(at) => (typed = textOf(line).slice(0, at).slice(-1))}
        />
      </div>
      <p class="sub">엔터 <span id="enters">{enters}</span>, 넣은 글자 <span id="typed">{typed}</span></p>
      <p class="sub" id="pieces">{JSON.stringify(line)}</p>
    </section>

    <section class="new">
      <h2 class="lab">코드 글 칸 (Tab 은 공백 4칸, Shift+Enter 를 아래에 센다)</h2>
      <div class="frame" id="code">
        <CodeFrame lang="rust" text={textOf(codeLine)}>
          <Line
            page={{ pages: {}, files: {}, users: {} }}
            pieces={codeLine}
            breaks
            code
            lang="rust"
            links={false}
            label="코드"
            onchange={(p) => (codeLine = p)}
            onenter={() => (enters += 1)}
            onbreak={() => (breaks += 1)}
          />
        </CodeFrame>
      </div>
      <p class="sub">Shift+Enter <span id="breaks">{breaks}</span></p>
      <p class="sub" id="code-pieces">{JSON.stringify(codeLine)}</p>
    </section>

    <section>
      <h2 class="lab">/ 메뉴 (아래 칸에 글자를 넣으면 걸러진다)</h2>
      <TextField label="/" bind:value={slash} onkeydown={(e) => slashMenu?.handleKey(e)} />
      <div class="pop gap"><Menu bind:this={slashMenu} label="블럭 종류" items={filterItems(BLOCK_ITEMS, slash)} empty="찾는 것이 없어요." onpick={(id) => say(BLOCK_ITEMS.find((i) => i.id === id)?.label ?? '')} /></div>
    </section>

    <section class="stack">
      <div>
        <h2 class="lab">리마인더</h2>
        <div class="pop"><ReminderMenu now={NOW} onpick={(at) => say(dateLabel(at))} /></div>
      </div>
      <div>
        <h2 class="lab">멘션</h2>
        <div class="pop"><Menu label="멘션" items={[{ id: '1', label: '수진', icon: 'user' }, { id: '2', label: '민호', icon: 'user' }]} onpick={() => say('불렀어요.')} /></div>
      </div>
      <div>
        <h2 class="lab">요청 글의 / 메뉴</h2>
        <div class="pop"><Menu label="넣기" items={REQUEST_ITEMS} onpick={() => {}} /></div>
      </div>
    </section>

    <section class="w2">
      <h2 class="lab">표 블럭, 열 다섯 종류</h2>
      <div class="tbwrap">
        <table class="tb">
          <thead><tr><th>내용</th><th>구분</th><th>일시</th><th>상태</th><th class="r">금액</th></tr></thead>
          <tbody>
            <tr><td>레일 조명 4구<br /><span class="sub">전구색으로</span></td><td><Tag kind={{ name: '조명', color: 1 }} /></td><td class="n">{dateLabel('2026-12-03T10:00')}</td><td><CheckBox label="상태" checked /></td><td class="r">184,000</td></tr>
            <tr><td>물푸레 상판</td><td><Tag kind={{ name: '목재', color: 2 }} /></td><td class="n">{dateLabel('2026-12-05T18:30')}</td><td><CheckBox label="상태" checked={false} /></td><td class="r">320,000</td></tr>
            <tr class="on"><td>낡은 책상 판매</td><td><Tag kind={{ name: '정리', color: 3 }} /></td><td class="n">{dateLabel('2026-12-06')}</td><td><CheckBox label="상태" checked={false} /></td><td class="r danger">-90,000</td></tr>
          </tbody>
          <tfoot><tr><td colspan="4" class="sub">합계</td><td class="r">414,000</td></tr></tfoot>
        </table>
      </div>
    </section>

    <section>
      <h2 class="lab">열 메뉴</h2>
      <div class="pop">
        {#key colType}
          <ColumnMenu type={colType} name={column} sort="asc" onrename={(n) => (column = n)} onpick={(id) => (id === 'remove' ? void removeColumn() : say(id))} />
        {/key}
      </div>
    </section>

    <section class="new">
      <h2 class="lab">열 종류 선택</h2>
      <div class="pop"><ColumnTypeMenu used={['내용', '일시']} onpick={(t, n) => ((colType = t), (column = n), say(n))} /></div>
    </section>

    <section class="new">
      <h2 class="lab">구분 목록 편집</h2>
      <div class="pop"><KindEditor {kinds} onchange={(k) => (kinds = k)} onremove={(k) => void removeKind(k)} newId={() => `n${++count}`} /></div>
    </section>

    <section class="new">
      <h2 class="lab">블럭 메뉴</h2>
      <div class="pop"><BlockMenu onpick={() => {}} /></div>
    </section>

    <section class="new">
      <h2 class="lab">년월일시분 선택</h2>
      <div class="pop"><DateTimePicker value={stamp} clearable onpick={(v) => ((stamp = v), say(dateLabel(v)))} onclear={() => say('비웠어요.')} /></div>
    </section>

    <section class="new">
      <h2 class="lab">달력</h2>
      <div class="pop"><MonthPicker value={picked} onpick={(d) => (picked = d)} /></div>
    </section>

    <section class="new">
      <h2 class="lab">알림 목록</h2>
      <div class="pop">
        <NoticeList {notices} onopen={(n) => (notices = notices.map((x) => (x.id === n.id ? { ...x, read: true } : x)))} onreadall={() => (notices = notices.map((x) => ({ ...x, read: true })))} />
      </div>
    </section>

    <section class="w2">
      <h2 class="lab">캘린더 보기</h2>
      <div class="cal">
        {#each WEEK as w (w)}<div class="h">{w}</div>{/each}
        <div class="o">29</div><div class="o">30</div><div><span class="now">1</span></div><div>2</div><div>3<span class="ev g1">레일 조명 4구</span></div><div>4</div><div>5<span class="ev g2">물푸레 상판</span></div>
        <div>6<span class="ev g3">낡은 책상 판매</span></div><div>7</div><div>8<span class="ev g2">벽 선반</span></div><div>9</div><div>10</div><div>11</div><div>12<span class="ev g4">페인트</span></div>
      </div>
    </section>

    <section>
      <h2 class="lab">썸네일, 크기 조절과 전환</h2>
      <div class="thumb"><Photo height={150} /><span class="pull"></span></div>
      <div class="row wrap gap">
        <Segmented label="모양" options={[{ value: 'thumb', label: '썸네일' }, { value: 'file', label: '파일' }]} value="thumb" onchange={() => {}} />
        <Button variant="ghost">보기</Button><Button variant="ghost">받기</Button>
      </div>
    </section>

    <section>
      <h2 class="lab">확인 모달</h2>
      <div class="pop modal"><ConfirmBody question={{ title: '이 열을 지울까요?', detail: '구매 표의 금액 12개가 함께 지워져요.', action: '지우기', danger: true }} onanswer={() => {}} /></div>
      <div class="gap"><Button onclick={() => void removeColumn()}>직접 띄워 보기</Button></div>
    </section>

    <section class="stack">
      <div>
        <h2 class="lab">진행</h2>
        <ProgressCard label="영수증 3장 올리는 중" value={0.62} />
      </div>
      <ProgressCard label="문서를 살펴보는 중" value={null} />
      <div class="toast"><ToastBody notice={{ message: '구매 표에 행 2개를 넣었어요.', action: { label: '되돌리기', run: () => {} } }} onaction={() => {}} /></div>
      <div><Button onclick={() => toast.show('구매 표에 행 2개를 넣었어요.', 6000, { label: '되돌리기', run: () => say('되돌렸어요.') })}>토스트 띄워 보기</Button></div>
    </section>

    <section>
      <h2 class="lab">연결 없음</h2>
      <div class="frame"><Offline onretry={() => {}} /></div>
    </section>

    <section class="w2 new">
      <h2 class="lab">처리 중인 요청</h2>
      <RequestBox note="구매 표에 행 2개를 넣는 중" value={0.62} oncancel={() => say('취소했어요.')}>아래 구매 표에 벽 선반 두 개를 더하고 합계를 예산에 맞춰 줘</RequestBox>
    </section>

    <section class="new">
      <h2 class="lab">답변 카드</h2>
      <AnswerCard
        question="목재 값이 지난달보다 올랐어?"
        answer={'물푸레 상판은 320,000 으로 지난달과 같아요.\n벽 선반은 이번에 처음 넣은 값이라 비교할 것이 없어요.'}
        pages={[{ label: '가계 정리', href: '#/', emoji: '1f45b' }]}
        onfollow={() => {}}
        onclose={() => say('닫았어요.')}
      />
    </section>

    <section class="w2 new">
      <h2 class="lab">충돌 선택</h2>
      <ConflictChoice mine="창가 쪽을 먼저 비우고 조명을 옮긴다. 목재는 물푸레나무로." saved="창가 쪽을 먼저 비운다. 조명은 다음 주에 옮긴다." savedAt="2026-12-01T09:18" onpick={() => {}} />
      <div class="gap"><ConflictChoice mine="벽 선반은 두 개만." saved={null} savedAt="2026-12-01T09:18" onpick={() => {}} /></div>
    </section>

    <section class="new">
      <h2 class="lab">로그인</h2>
      <div class="frame login"><LoginForm error="아이디 또는 비밀번호가 올바르지 않아요." onsubmit={() => {}} /></div>
    </section>

    <section>
      <h2 class="lab">설정</h2>
      <SettingsView
        {push}
        autostart
        installer="0.1.0"
        {theme}
        name={kitName}
        claude={{ text: '연결됐어요' }}
        backup={{ text: dateLabel('2026-12-01T04:10') }}
        onpush={(v) => (push = v)}
        ontheme={(t) => applyTheme((theme = t))}
        onlogout={() => {}}
        onrename={async (n) => (n.trim() === '민수' ? '다른 사람이 쓰는 이름이에요.' : ((kitName = n.trim()), ''))}
      />
    </section>

    <section class="w2">
      <h2 class="lab">이미지 뷰어</h2>
      <div class="viewer">
        <div class="row"><span>창가.jpg</span><span class="num">2 / 5</span><span class="grow"></span><span class="num">확대 120%</span><span>받기</span><span>닫기</span></div>
        <div class="row"><div class="sidep"><Photo height={130} /></div><div class="grow"><Photo height={150} /></div><div class="sidep"><Photo height={130} /></div></div>
      </div>
    </section>

    <section class="w3">
      <h2 class="lab">아래 막대</h2>
      <div class="dockrow"><Dock items={['new', 'search', 'ai', 'notices']} active={dock} unread={2} onpick={(id) => (dock = id)} /></div>
      <div class="dockrow"><Dock items={['tree', 'new', 'search', 'ai', 'notices']} active={null} unread={0} onpick={(id) => (dock = id)} /></div>
    </section>

    <section>
      <h2 class="lab">모바일 프롬프트</h2>
      <PromptBar ready={ask.length > 0} onsend={() => ((ask = []), say('보냈어요.'))}>
        <Line page={{ pages: {}, files: {}, users: {} }} pieces={ask} breaks label="요청" placeholder="Claude에게 요청 ('/'로 파일과 페이지 넣기)" onchange={(c) => (ask = c)} />
      </PromptBar>
    </section>

    <section class="w2">
      <h2 class="lab">띄우는 메뉴</h2>
      <div class="row wrap">
        <Button bind:el={anchor} onclick={() => (open = open === 'block' ? null : 'block')}>블럭 메뉴</Button>
        <Button bind:el={dateAnchor} onclick={() => (open = open === 'date' ? null : 'date')}>{dateLabel(stamp)}</Button>
        <Button bind:el={remindAnchor} onclick={() => (open = open === 'remind' ? null : 'remind')}>{remind ? dateLabel(remind) : '리마인더'}</Button>
      </div>
    </section>
  </div>
</div>

{#if open === 'block' && anchor}
  <Popover label="블럭 메뉴" {anchor} width={280} onclose={() => (open = null)}><BlockMenu focus onpick={() => (open = null)} onclose={() => (open = null)} /></Popover>
{:else if open === 'date' && dateAnchor}
  <Popover label="일시" anchor={dateAnchor} width={410} onclose={() => (open = null)}>
    <DateTimePicker value={stamp} onpick={(v) => ((stamp = v), (open = null))} />
  </Popover>
{:else if open === 'remind' && remindAnchor}
  <Popover label="리마인더" anchor={remindAnchor} width={400} onclose={() => (open = null)}>
    <ReminderMenu focus value={remind} onpick={(at) => ((remind = at), (open = null))} onclose={() => (open = null)} />
  </Popover>
{/if}

<Confirm />
<Toast />

<style>
  .scroll { position: fixed; inset: 0; overflow: auto; }
  .bar { position: sticky; top: 0; z-index: 40; display: flex; align-items: center; padding: 12px 72px; border-bottom: 1px solid var(--line); background: var(--bg); }
  .kit { display: grid; grid-auto-flow: dense; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 44px 40px; align-content: start; padding: 40px 72px 120px; font-size: var(--fs-menu); }
  .kit > * { min-width: 0; }
  .w2 { grid-column: span 2; }
  .w3 { grid-column: 1 / -1; }
  .lab { font-size: var(--fs-small); color: var(--sub); margin-bottom: 12px; }
  .big { font-size: 40px; margin-top: 8px; }
  .body { font-size: var(--fs-body); margin: 6px 0 14px; }
  .sw { display: flex; }
  .sw i { flex: 1; height: 54px; }
  .sw .panel { background: var(--panel); }
  .sw .raise { background: var(--raise); }
  .sw .acc { background: var(--acc); }
  .row { display: flex; align-items: center; gap: 10px; }
  .wrap { flex-wrap: wrap; }
  .gap { margin-top: 16px; }
  .row.gap { margin-bottom: 16px; }
  .stack { display: flex; flex-direction: column; gap: 24px; }
  .blocks { padding-left: 34px; font-size: var(--fs); }
  .modal { padding: 24px; }
  .login { display: flex; justify-content: center; padding: 32px 20px 14px; }
  .colors { display: grid; grid-template-columns: repeat(auto-fill, minmax(92px, 1fr)); gap: 20px 16px; }
  .color { display: flex; flex-direction: column; align-items: flex-start; gap: 8px; }
  .color .ev { align-self: stretch; margin: 0; font-size: var(--fs-tiny); }
  .thumb { position: relative; outline: 2px solid var(--acc); outline-offset: 3px; border-radius: var(--r); }
  .pull { position: absolute; right: -8px; top: 62px; width: 8px; height: 30px; border-radius: 8px; background: var(--acc); }
  .viewer { border-radius: var(--r2); padding: 16px; background: var(--view); color: var(--viewink); }
  .viewer .row + .row { margin-top: 12px; }
  .sidep { width: 70px; opacity: 0.4; }
  .dockrow { display: flex; justify-content: center; overflow-x: auto; padding: 4px 4px 60px; }
  @media (max-width: 1279.98px) {
    .kit { grid-template-columns: repeat(2, minmax(0, 1fr)); padding: 32px 40px 120px; }
    .bar { padding: 12px 40px; }
  }
  @media (max-width: 767.98px) {
    .kit { grid-template-columns: minmax(0, 1fr); gap: 36px; padding: 24px 22px 120px; }
    .w2 { grid-column: auto; }
    .bar { padding: 10px 22px; }
    .dockrow { justify-content: flex-start; }
  }
</style>
