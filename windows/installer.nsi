Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
Name "CopyGlow"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\CopyGlow"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "icon.ico"
UninstallIcon "icon.ico"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\CopyGlow"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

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
  Delete "$SMPROGRAMS\CopyGlow.lnk"
  Delete "$INSTDIR\CopyGlow.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\CPUI-NOTICE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "CopyGlow"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
