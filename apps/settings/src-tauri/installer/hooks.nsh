; The dock (novanner.exe) is a bundled sidecar, not the Tauri main binary, so the
; installer stops and starts it itself.
;
; Novanner by TonyMorony: every name here is Novanner's own; the original
; shell's process, folders and registry key are never touched.

; Quits the dock, gives the Windows taskbar back and waits for every
; novanner.exe (dock and watchdog) to exit, so its file can be replaced.
!macro NOVANNER_STOP_DOCK
  ${If} ${FileExists} "$INSTDIR\novanner.exe"
    ExecWait '"$INSTDIR\novanner.exe" --restore'
    StrCpy $R8 0
    ${Do}
      nsis_tauri_utils::FindProcessCurrentUser "novanner.exe"
      Pop $R9
      ${If} $R9 <> 0
        ${Break}
      ${EndIf}
      ${If} $R8 >= 50
        ; Still running after 5 s: force it, then restore the taskbar the
        ; killed watchdog can no longer restore.
        nsis_tauri_utils::KillProcessCurrentUser "novanner.exe"
        Pop $R9
        Sleep 300
        ExecWait '"$INSTDIR\novanner.exe" --restore'
        ${Break}
      ${EndIf}
      Sleep 100
      IntOp $R8 $R8 + 1
    ${Loop}
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro NOVANNER_STOP_DOCK
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Updates keep whatever the user chose in Settings.
  ${If} $UpdateMode <> 1
    ExecWait '"$INSTDIR\novanner.exe" --autostart on'
  ${EndIf}
  ; Unelevated, even if the installer was run as administrator.
  nsis_tauri_utils::RunAsUser "$INSTDIR\novanner.exe" ""
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro NOVANNER_STOP_DOCK
  ; Removes the logon task (and an older Run entry), which would otherwise
  ; keep pointing at the deleted novanner.exe. Updates keep it.
  ${If} $UpdateMode <> 1
  ${AndIf} ${FileExists} "$INSTDIR\novanner.exe"
    ExecWait '"$INSTDIR\novanner.exe" --autostart off'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    SetShellVarContext current
    ; Novanner's local state (icon cache, plugin list) is disposable.
    RmDir /r "$LOCALAPPDATA\Novanner"
    ; Where Novanner remembers its install folder and autostart choice.
    DeleteRegKey HKCU "Software\NovannerByTonyMorony"
    ${If} $DeleteAppDataCheckboxState = 1
      RmDir /r "$APPDATA\Novanner"
    ${EndIf}
  ${EndIf}
!macroend
