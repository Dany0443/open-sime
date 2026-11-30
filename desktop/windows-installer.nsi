Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "WordFunc.nsh"

!define APP "Open SIME Desktop"
!define APP_EXE "${APP}.exe"
; Keep the previous installation location and registry identity for upgrades.
!define PREVIOUS_APP "Open SIME Native"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenSIMENative"
!define MUI_ICON "assets\icon.ico"
!define MUI_UNICON "${MUI_ICON}"

Name "${APP}"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\${PREVIOUS_APP}"
VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} Setup"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "Open SIME Contributors"

!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
    SetShellVarContext current
    ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "DisplayVersion"
    StrCmp $0 "" done
    ${VersionCompare} "${APP_VERSION}" "$0" $1
    StrCmp $1 2 0 done
    IfSilent +2
    MessageBox MB_OK|MB_ICONSTOP "A newer version of ${APP} is already installed."
    SetErrorLevel 1
    Quit
done:
FunctionEnd

Section "${APP}"
    SetOutPath "$INSTDIR"
    ClearErrors
    GetTempFileName $0 "$INSTDIR"
    IfErrors install_failed
    File /oname=$0 "${BINARY}"
    IfErrors replace_failed
    ; Replace the executable only after the full new file has been extracted.
    System::Call 'kernel32::MoveFileExW(w r0, w "$INSTDIR\${APP_EXE}", i 9) i.r1'
    StrCmp $1 0 replace_failed

    ClearErrors
    File /oname=LICENSE.txt "..\LICENSE"
    File /oname=LICENSE-Roboto.txt "fonts\LICENSE-Roboto"
    File /oname=Open-SIME.ico "assets\icon.ico"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\Open-SIME.ico"
    CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\Open-SIME.ico"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "Open SIME Contributors"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\Open-SIME.ico"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
    IfErrors install_failed
    Delete "$INSTDIR\${PREVIOUS_APP}.exe"
    Delete "$SMPROGRAMS\${PREVIOUS_APP}.lnk"
    Delete "$DESKTOP\${PREVIOUS_APP}.lnk"
    Goto done
replace_failed:
    Delete "$0"
install_failed:
    IfSilent +2
    MessageBox MB_OK|MB_ICONSTOP "Setup could not complete. Close Open SIME Desktop and run Setup again."
    SetErrorLevel 1
    Abort
done:
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    ClearErrors
    Delete "$INSTDIR\${APP_EXE}"
    IfErrors uninstall_failed
    Delete "$DESKTOP\${APP}.lnk"
    Delete "$SMPROGRAMS\${APP}.lnk"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    Delete "$INSTDIR\LICENSE.txt"
    Delete "$INSTDIR\LICENSE-Roboto.txt"
    Delete "$INSTDIR\Open-SIME.ico"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    Goto done
uninstall_failed:
    IfSilent +2
    MessageBox MB_OK|MB_ICONSTOP "Close Open SIME Desktop before uninstalling."
    SetErrorLevel 1
    Abort
done:
SectionEnd
