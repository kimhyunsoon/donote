; 설치 시작 화면의 기본 안내는 다른 프로그램을 닫으라고 하지만 두노트 설치에는 필요 없어 짧게 바꾼다.
!define MUI_WELCOMEPAGE_TEXT "두노트를 이 컴퓨터에 설치해요.$\r$\n$\r$\n$_CLICK"

; 윈도우는 바로 가기 아이콘을 '파일 경로와 번호'로 캐시한다. exe 경로가 그대로면 업데이트로 그림이 바뀌어도
; 바탕 화면, 시작 메뉴, 작업 표시줄에 고정한 아이콘이 옛 그림으로 남는다.
; 그래서 버전마다 이름이 다른 ico 를 깔고 바로 가기가 그 파일을 가리키게 한 뒤 셸에 아이콘이 바뀌었다고 알린다.
!define DONOTE_ICON "icon-${VERSION}.ico"
; 매크로를 펼치는 곳은 installer.nsi 라서 이 파일의 폴더를 여기서 적어 둔다
!define DONOTE_HOOK_DIR "${__FILEDIR__}"

; 바로 가기가 이 앱의 exe 를 가리킬 때만 아이콘 위치를 바꾼다. $0~$3 을 쓴다
!macro DonoteSetShortcutIcon shortcut
  ${If} ${FileExists} "${shortcut}"
    !insertmacro IsShortcutTarget "${shortcut}" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $0
    ${If} $0 = 1
      !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
      ${If} $0 P<> 0
        ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
        ${If} $1 P<> 0
          ${IPersistFile::Load} $1 '("${shortcut}", ${STGM_READWRITE})'
          ${IShellLink::SetIconLocation} $0 '("$INSTDIR\${DONOTE_ICON}", 0)'
          ${IPersistFile::Save} $1 '("${shortcut}", 1)'
          ${IUnknown::Release} $1 ""
        ${EndIf}
        ${IUnknown::Release} $0 ""
      ${EndIf}
      ; 0x2000 = SHCNE_UPDATEITEM, 0x5 = SHCNF_PATHW
      System::Call 'shell32::SHChangeNotify(i 0x2000, i 0x5, w "${shortcut}", p 0)'
    ${EndIf}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; 앞 버전의 ico 는 지우고 이번 버전 것만 둔다
  Delete "$INSTDIR\icon-*.ico"
  SetOutPath "$INSTDIR"
  File "/oname=${DONOTE_ICON}" "${DONOTE_HOOK_DIR}/icons/icon.ico"

  !insertmacro DonoteSetShortcutIcon "$DESKTOP\${PRODUCTNAME}.lnk"
  !insertmacro DonoteSetShortcutIcon "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  !insertmacro DonoteSetShortcutIcon "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
  ; 작업 표시줄에 고정한 것. 고정할 때 윈도우가 이름을 정하므로 폴더 안을 모두 본다
  FindFirst $R0 $R1 "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\*.lnk"
  ${DoWhile} $R1 != ""
    !insertmacro DonoteSetShortcutIcon "$APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\$R1"
    FindNext $R0 $R1
  ${Loop}
  FindClose $R0

  ; 0x08000000 = SHCNE_ASSOCCHANGED: 셸이 아이콘 캐시를 다시 읽게 한다
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  ; ie4uinit -show 는 사용자 아이콘 캐시를 새로 만든다. 32비트 설치 프로그램이라 System32 로 가도록 경로 바꾸기를 끈다
  ${If} ${RunningX64}
    ${DisableX64FSRedirection}
  ${EndIf}
  nsExec::Exec '"$SYSDIR\ie4uinit.exe" -show'
  Pop $0
  ${If} ${RunningX64}
    ${EnableX64FSRedirection}
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "$INSTDIR\icon-*.ico"
  RMDir "$INSTDIR"
!macroend
