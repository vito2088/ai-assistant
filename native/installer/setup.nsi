Unicode true
!include "MUI2.nsh"
Name "桌面小助手"
OutFile "assistant-native_${VERSION}_windows_x64-setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\my-assistant"
InstallDirRegKey HKCU "Software\AssistantNative" "InstallDir"
Icon "..\assets\icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\my-assistant.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AssistantNative"
Section
    SetOutPath "$INSTDIR"
    SetOverwrite on
    File /oname=my-assistant.exe "${BINARY}"
    WriteUninstaller "$INSTDIR\uninstall.exe"
    WriteRegStr HKCU "Software\AssistantNative" "InstallDir" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "DisplayName" "桌面小助手"
    WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\my-assistant.exe"
    WriteRegStr HKCU "${KEY}" "UninstallString" '$\"$INSTDIR\uninstall.exe$\"'
    CreateShortcut "$SMPROGRAMS\桌面小助手.lnk" "$INSTDIR\my-assistant.exe"
SectionEnd
Section "Uninstall"
    Delete "$INSTDIR\my-assistant.exe"
    Delete "$INSTDIR\uninstall.exe"
    Delete "$SMPROGRAMS\桌面小助手.lnk"
    DeleteRegKey HKCU "${KEY}"
    DeleteRegKey HKCU "Software\AssistantNative"
    RMDir "$INSTDIR"
SectionEnd
