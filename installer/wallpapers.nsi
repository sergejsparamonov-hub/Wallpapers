; Wallpapers — per-user installer (no admin rights needed).
; Build: makensis /DVERSION=0.1.1 installer/wallpapers.nsi   (build.sh does this)
;   Setup.exe          normal install with a language choice and pages
;   Setup.exe /S       silent install (used by the in-app updater), starts the app at the end
;   uninstall.exe /S   silent uninstall (keeps settings and pictures)

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!define APP "Wallpapers"
!define EXE "wallpapers.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Wallpapers"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APP}"
OutFile "..\dist\Wallpapers-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\Wallpapers"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "${APP}"
VIAddVersionKey /LANG=0 "FileDescription" "${APP} setup"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "Wallpapers"

!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!define MUI_ICON "..\res\app.ico"
!define MUI_UNICON "..\res\app.ico"
!define MUI_ABORTWARNING
!define MUI_LANGDLL_ALLLANGUAGES
!define MUI_LANGDLL_REGISTRY_ROOT HKCU
!define MUI_LANGDLL_REGISTRY_KEY "Software\Wallpapers"
!define MUI_LANGDLL_REGISTRY_VALUENAME "InstallerLanguage"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"

Var StartWithWindows
Var DesktopIcon
Var ChkStart
Var ChkDesktop

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
Page custom OptionsPage OptionsLeave
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Latvian"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "Ukrainian"
!insertmacro MUI_RESERVEFILE_LANGDLL

LangString OptTitle ${LANG_ENGLISH} "Options"
LangString OptTitle ${LANG_LATVIAN} "Iespējas"
LangString OptTitle ${LANG_RUSSIAN} "Параметры"
LangString OptTitle ${LANG_UKRAINIAN} "Параметри"
LangString OptSub ${LANG_ENGLISH} "Choose how Wallpapers starts."
LangString OptSub ${LANG_LATVIAN} "Izvēlieties, kā Wallpapers startē."
LangString OptSub ${LANG_RUSSIAN} "Выберите, как запускается Wallpapers."
LangString OptSub ${LANG_UKRAINIAN} "Виберіть, як запускається Wallpapers."
LangString OptStart ${LANG_ENGLISH} "Start with Windows"
LangString OptStart ${LANG_LATVIAN} "Startēt kopā ar Windows"
LangString OptStart ${LANG_RUSSIAN} "Запускать вместе с Windows"
LangString OptStart ${LANG_UKRAINIAN} "Запускати разом із Windows"
LangString OptDesktop ${LANG_ENGLISH} "Shortcut on the desktop"
LangString OptDesktop ${LANG_LATVIAN} "Saīsne uz darbvirsmas"
LangString OptDesktop ${LANG_RUSSIAN} "Ярлык на рабочем столе"
LangString OptDesktop ${LANG_UKRAINIAN} "Ярлик на робочому столі"
LangString LnkSettings ${LANG_ENGLISH} "Wallpapers Settings"
LangString LnkSettings ${LANG_LATVIAN} "Wallpapers iestatījumi"
LangString LnkSettings ${LANG_RUSSIAN} "Настройки Wallpapers"
LangString LnkSettings ${LANG_UKRAINIAN} "Налаштування Wallpapers"
LangString LnkUninstall ${LANG_ENGLISH} "Uninstall Wallpapers"
LangString LnkUninstall ${LANG_LATVIAN} "Atinstalēt Wallpapers"
LangString LnkUninstall ${LANG_RUSSIAN} "Удалить Wallpapers"
LangString LnkUninstall ${LANG_UKRAINIAN} "Видалити Wallpapers"
LangString AskSettings ${LANG_ENGLISH} "Delete the settings too?$\n$\n$APPDATA\Wallpapers"
LangString AskSettings ${LANG_LATVIAN} "Dzēst arī iestatījumus?$\n$\n$APPDATA\Wallpapers"
LangString AskSettings ${LANG_RUSSIAN} "Удалить и настройки?$\n$\n$APPDATA\Wallpapers"
LangString AskSettings ${LANG_UKRAINIAN} "Видалити й налаштування?$\n$\n$APPDATA\Wallpapers"
LangString AskPictures ${LANG_ENGLISH} "Delete the downloaded pictures too (also the Liked ones)?$\n$\n$PICTURES\Wallpapers"
LangString AskPictures ${LANG_LATVIAN} "Dzēst arī lejupielādētos attēlus (arī Patīk)?$\n$\n$PICTURES\Wallpapers"
LangString AskPictures ${LANG_RUSSIAN} "Удалить и скачанные картинки (также «Нравится»)?$\n$\n$PICTURES\Wallpapers"
LangString AskPictures ${LANG_UKRAINIAN} "Видалити й завантажені зображення (також «Подобається»)?$\n$\n$PICTURES\Wallpapers"
LangString FileBusy ${LANG_ENGLISH} "Wallpapers is still running. Close it (tray icon → Exit) and press Retry."
LangString FileBusy ${LANG_LATVIAN} "Wallpapers joprojām darbojas. Aizveriet to (paziņojumu ikona → Iziet) un nospiediet Atkārtot."
LangString FileBusy ${LANG_RUSSIAN} "Wallpapers ещё работает. Закройте его (значок в трее → Выход) и нажмите «Повтор»."
LangString FileBusy ${LANG_UKRAINIAN} "Wallpapers ще працює. Закрийте його (значок у треї → Вихід) і натисніть «Повторити»."

; ---------------------------------------------------------------- helpers

; Asks a running copy to quit and waits until the exe can be written (max ~6 s).
!macro StopApp UN
Function ${UN}StopApp
  IfFileExists "$INSTDIR\${EXE}" 0 done
  ExecWait '"$INSTDIR\${EXE}" --quit'
  StrCpy $0 0
  loop:
    ClearErrors
    FileOpen $1 "$INSTDIR\${EXE}" a
    IfErrors 0 free
    IntOp $0 $0 + 1
    IntCmp $0 20 busy
    Sleep 300
    Goto loop
  busy:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(FileBusy)" /SD IDCANCEL IDRETRY loop
    Abort
  free:
    FileClose $1
  done:
FunctionEnd
!macroend
!insertmacro StopApp ""
!insertmacro StopApp "un."

Function .onInit
  StrCpy $StartWithWindows ${BST_CHECKED}
  StrCpy $DesktopIcon ${BST_UNCHECKED}
  ${IfNot} ${Silent}
    !insertmacro MUI_LANGDLL_DISPLAY
  ${EndIf}
FunctionEnd

Function OptionsPage
  !insertmacro MUI_HEADER_TEXT "$(OptTitle)" "$(OptSub)"
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateCheckbox} 0 10u 100% 12u "$(OptStart)"
  Pop $ChkStart
  ${NSD_SetState} $ChkStart $StartWithWindows
  ${NSD_CreateCheckbox} 0 30u 100% 12u "$(OptDesktop)"
  Pop $ChkDesktop
  ${NSD_SetState} $ChkDesktop $DesktopIcon
  nsDialogs::Show
FunctionEnd

Function OptionsLeave
  ${NSD_GetState} $ChkStart $StartWithWindows
  ${NSD_GetState} $ChkDesktop $DesktopIcon
FunctionEnd

; ---------------------------------------------------------------- install

Section "Wallpapers" SecMain
  SectionIn RO
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  Call StopApp
  File "..\dist\${EXE}"
  File "..\README.md"
  File "..\CHANGELOG.md"
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Wallpapers"
  CreateShortcut "$SMPROGRAMS\Wallpapers\Wallpapers.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\${EXE}" 0
  CreateShortcut "$SMPROGRAMS\Wallpapers\$(LnkSettings).lnk" "$INSTDIR\${EXE}" "--settings" "$INSTDIR\${EXE}" 0
  CreateShortcut "$SMPROGRAMS\Wallpapers\$(LnkUninstall).lnk" "$INSTDIR\uninstall.exe"
  ${If} $DesktopIcon == ${BST_CHECKED}
    CreateShortcut "$DESKTOP\Wallpapers.lnk" "$INSTDIR\${EXE}" "" "$INSTDIR\${EXE}" 0
  ${EndIf}

  ; the app reads this on its first start (and writes it again from Settings → Start with Windows)
  ${If} $StartWithWindows == ${BST_CHECKED}
    WriteRegStr HKCU "${RUN_KEY}" "Wallpapers" '"$INSTDIR\${EXE}"'
  ${Else}
    DeleteRegValue HKCU "${RUN_KEY}" "Wallpapers"
  ${EndIf}

  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "Wallpapers"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "Wallpapers"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" 2500

  ; silent install (update): start the app again
  IfSilent 0 +2
  Exec '"$INSTDIR\${EXE}"'
SectionEnd

; ---------------------------------------------------------------- uninstall

Function un.onInit
  !insertmacro MUI_UNGETLANGUAGE
FunctionEnd

Section "Uninstall"
  SetShellVarContext current
  Call un.StopApp
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\Wallpapers\*.lnk"
  RMDir "$SMPROGRAMS\Wallpapers"
  Delete "$DESKTOP\Wallpapers.lnk"
  DeleteRegValue HKCU "${RUN_KEY}" "Wallpapers"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Wallpapers"

  ; app data: current wallpaper image, weather cache, log, downloaded updates
  RMDir /r "$LOCALAPPDATA\Wallpapers"

  MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "$(AskSettings)" /SD IDNO IDNO keep_settings
    RMDir /r "$APPDATA\Wallpapers"
  keep_settings:
  MessageBox MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION "$(AskPictures)" /SD IDNO IDNO keep_pictures
    RMDir /r "$PICTURES\Wallpapers"
  keep_pictures:
SectionEnd
