Unicode True
!include "MUI2.nsh"
Name "Message Saver Bot V2.2"
OutFile "MessageSaverBot-Setup.exe"
InstallDir "$LOCALAPPDATA\MessageSaverBotV2"
RequestExecutionLevel user
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TEXT "Open Message Saver Bot V2 in the Start menu and select Open Setup Folder.$\r$\n$\r$\nFill in .env and config.toml before using Start Bot. Choose Terminal, Website or Both on startup. See README.md for separate tokens and optional DM saving."
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"
Section "Message Saver Bot V2"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "..\Discord-Bot\target\release\discord_client.exe"
  File "..\Discord-Bot\.env.example"
  File "..\Discord-Bot\config.example.toml"
  File "..\README.md"
  SetOverwrite off
  File /oname=.env "..\Discord-Bot\.env.example"
  File /oname=config.toml "..\Discord-Bot\config.example.toml"
  SetOverwrite on
  CreateDirectory "$SMPROGRAMS\Message Saver Bot V2"
  CreateShortCut "$SMPROGRAMS\Message Saver Bot V2\Start Bot.lnk" "$INSTDIR\discord_client.exe"
  CreateShortCut "$SMPROGRAMS\Message Saver Bot V2\Open Protected Logs.lnk" "$INSTDIR\discord_client.exe" "--logs"
  CreateShortCut "$SMPROGRAMS\Message Saver Bot V2\Open Setup Folder.lnk" "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd
Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Message Saver Bot V2\Start Bot.lnk"
  Delete "$SMPROGRAMS\Message Saver Bot V2\Open Protected Logs.lnk"
  Delete "$SMPROGRAMS\Message Saver Bot V2\Open Setup Folder.lnk"
  RMDir "$SMPROGRAMS\Message Saver Bot V2"
  Delete "$INSTDIR\discord_client.exe"
  Delete "$INSTDIR\.env.example"
  Delete "$INSTDIR\config.example.toml"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\Uninstall.exe"
  ; Preserve local credentials, configuration and archive; delete manually when no longer needed.
  RMDir "$INSTDIR"
SectionEnd
