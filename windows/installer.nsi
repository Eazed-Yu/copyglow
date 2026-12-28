Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
Name "CopyGlow"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\CopyGlow"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CopyGlow"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

LangString Busy ${LANG_ENGLISH} "Cannot update $INSTDIR\CopyGlow.exe. Exit CopyGlow from the tray and check folder permissions, then retry."
LangString Busy ${LANG_SIMPCHINESE} "无法更新 $INSTDIR\CopyGlow.exe。请从托盘退出 CopyGlow，检查目录写入权限后重试。"

; WM_CLOSE only hides the settings window. Ask the existing message loop to
; exit via WM_QUIT, but leave portable and machine-wide installs alone.
!macro ReleaseExecutable
retry:
  IfFileExists "$INSTDIR\CopyGlow.exe" 0 ready
  FindWindow $0 "CopyGlow.Settings"
  StrCmp $0 0 checkFile
  System::Call 'user32::GetWindowThreadProcessId(p r0, *i .r1) i.r2'
  StrCmp $2 0 checkFile
  System::Call 'kernel32::OpenProcess(i 0x101000, i 0, i r1) p.r3'
  StrCmp $3 0 checkFile
  System::Call 'kernel32::QueryFullProcessImageNameW(p r3, i 0, w .r4, *i ${NSIS_MAX_STRLEN}) i.r5'
  StrCmp $5 0 closeProcess
  StrCmp $4 "$INSTDIR\CopyGlow.exe" 0 closeProcess
  System::Call 'user32::PostThreadMessageW(i r2, i 0x0012, p 0, p 0) i.r5'
  StrCmp $5 0 closeProcess
  System::Call 'kernel32::WaitForSingleObject(p r3, i 5000)'
closeProcess:
  System::Call 'kernel32::CloseHandle(p r3)'
checkFile:
  ; OPEN_EXISTING checks write access without truncating the old executable.
  System::Call 'kernel32::CreateFileW(w "$INSTDIR\CopyGlow.exe", i 0x40000000, i 7, p 0, i 3, i 0, p 0) p.r0'
  StrCmp $0 -1 busy
  System::Call 'kernel32::CloseHandle(p r0)'
  Goto ready
busy:
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Busy)" /SD IDCANCEL IDRETRY retry
  Abort
ready:
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "A 64-bit version of Windows is required."
    Abort
  ${EndIf}
!if "${ARCH}" == "arm64"
  ${IfNot} ${IsNativeARM64}
    MessageBox MB_ICONSTOP "Windows on ARM64 is required."
    Abort
  ${EndIf}
!endif
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  !insertmacro ReleaseExecutable
  File "${SOURCE}\CopyGlow.exe"
  File "${SOURCE}\LICENSE"
  File "${SOURCE}\CPUI-NOTICE.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\CopyGlow.lnk" "$INSTDIR\CopyGlow.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "CopyGlow"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\CopyGlow.exe"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  !insertmacro ReleaseExecutable
  Delete "$SMPROGRAMS\CopyGlow.lnk"
  Delete "$INSTDIR\CopyGlow.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\CPUI-NOTICE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "CopyGlow"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
