; ============================================================
; Notion 项目面板 —— NSIS 安装器自定义钩子
; 安装开始前询问是否“开机自动启动”，按选择写注册表。
; 值名 notion-project-cards 与程序内 tauri-plugin-autostart
; 使用的键完全一致，可双向同步。卸载时清理。
; 本文件以 UTF-8 BOM 保存，中文才能正常显示。
; ============================================================
!include LogicLib.nsh

Var AutoStartWanted

!macro NSIS_HOOK_PREINSTALL
  StrCpy $AutoStartWanted "0"
  ; 默认焦点在“否”；静默安装不会弹窗，保持默认不开机启动
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2|MB_TOPMOST "是否让 Notion 项目面板在开机时自动启动？$\r$\n（之后可在程序设置里随时更改）" IDNO +2
  StrCpy $AutoStartWanted "1"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $AutoStartWanted == "1"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "notion-project-cards" '"$INSTDIR\notion-project-cards.exe"'
    WriteRegBin HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "notion-project-cards" 020000000000000000000000
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "notion-project-cards"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "notion-project-cards"
!macroend
