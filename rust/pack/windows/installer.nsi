; The Windows installer: for this user only, so Windows asks for no administrator. Run by make_windows.sh.
; An update runs it with /S /UPDATE: nothing is asked, it waits for the old WizLab to end and opens the new one.
Unicode true
!include MUI2.nsh
!include x64.nsh
!include FileFunc.nsh
; the folder and the key keep "Rust" in their names, so that they are not those of the Electron app
Name "WizLab"
OutFile "..\..\dist\WizLab-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\WizLab Rust"
RequestExecutionLevel user
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "WizLab"
VIAddVersionKey "FileDescription" "WizLab Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" ""
!define MUI_ICON "..\icon\WizLab.ico"
!define MUI_UNICON "..\icon\WizLab.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\WizLab.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!define GONE "Software\Microsoft\Windows\CurrentVersion\Uninstall\WizLab Rust"
Var Update
Var Tries

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "WizLab needs 64-bit Windows 10 or 11." /SD IDOK
    Abort
  ${EndIf}
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Update "1"
  ${EndIf}
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  ; a running WizLab keeps its file: wait for it, or ask, but never end it, since it may be working
  StrCpy $Tries 0
  again:
  ClearErrors
  SetOverwrite try
  File "${FROM}\WizLab.exe"
  SetOverwrite on
  IfErrors 0 written
    IntOp $Tries $Tries + 1
    ${If} $Update == "1"
    ${AndIf} $Tries < 120
      Sleep 500
      Goto again
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "WizLab is open. Close it, then press Retry." /SD IDCANCEL IDRETRY again
    Abort
  written:
  File "${FROM}\Licences.txt"
  ; the helpers anew: a library of an older version must not stay beside the new ones
  RMDir /r "$INSTDIR\bin"
  SetOutPath "$INSTDIR\bin"
  File "${FROM}\bin\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  ; what versions before 0.5 called themselves
  Delete "$SMPROGRAMS\WizLab Rust.lnk"
  Delete "$DESKTOP\WizLab Rust.lnk"
  CreateShortcut "$SMPROGRAMS\WizLab.lnk" "$INSTDIR\WizLab.exe"
  ${If} $Update != "1"
    CreateShortcut "$DESKTOP\WizLab.lnk" "$INSTDIR\WizLab.exe"
  ${EndIf}
  WriteRegStr HKCU "${GONE}" "DisplayName" "WizLab"
  WriteRegStr HKCU "${GONE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${GONE}" "Publisher" "Adzim"
  WriteRegStr HKCU "${GONE}" "DisplayIcon" "$INSTDIR\WizLab.exe"
  WriteRegStr HKCU "${GONE}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${GONE}" "NoModify" 1
  WriteRegDWORD HKCU "${GONE}" "NoRepair" 1
  ${If} $Update == "1"
    Exec '"$INSTDIR\WizLab.exe"'
  ${EndIf}
SectionEnd

; What was made with WizLab, and its settings, stay.
Section Uninstall
  gone:
  ClearErrors
  Delete "$INSTDIR\WizLab.exe"
  IfErrors 0 free
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "WizLab is open. Close it, then press Retry." /SD IDCANCEL IDRETRY gone
    Abort
  free:
  RMDir /r "$INSTDIR\bin"
  Delete "$INSTDIR\Licences.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\WizLab.lnk"
  Delete "$DESKTOP\WizLab.lnk"
  DeleteRegKey HKCU "${GONE}"
SectionEnd
