; Instalador de Norbanner ft TonyMorony (fork de Norbanner con plugins web).
; Por usuario, convive con el Norbanner original: carpeta, exes y config
; propios. No activa autostart; al final ofrece ejecutar el fork
; (casilla marcada, ft.13; no debe correr a la vez que el original).
Unicode True
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define PRODUCT "Norbanner ft TonyMorony"
!define VERSION "0.2.0+ft.14"
!define PUBLISHER "TonyMorony (fork de Norbanner)"
!define RELDIR "..\target\x86_64-pc-windows-msvc\release"

Name "${PRODUCT}"
OutFile "..\NorbannerFtTonyMorony_0.2.0-ft.14_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\NorbannerFtTonyMorony"
InstallDirRegKey HKCU "Software\NorbannerFtTonyMorony" "InstallDir"
VIProductVersion "0.2.0.14"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "Instalador de ${PRODUCT}"

!include "MUI2.nsh"
!define MUI_ICON "..\assets\brand\norbanner.ico"
!define MUI_UNICON "..\assets\brand\norbanner.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_TEXT "Norbanner ft TonyMorony quedó instalado junto a tu Norbanner original, sin tocarlo.$\r$\n$\r$\nAntes de abrirlo, cierra el Norbanner original: los dos shells no deben correr a la vez (se pelean por la barra de tareas).$\r$\n$\r$\nTus plugins viven en %APPDATA%\NorbannerFtTonyMorony\plugins y su configuración en %APPDATA%\NorbannerFtTonyMorony\shell.json."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\norbanner-ft.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Ejecutar Norbanner ft TonyMorony"
; Sin MUI_FINISHPAGE_RUN_NOTCHECKED: la casilla va marcada por defecto.
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "Spanish"

Section "Instalar"
  SetShellVarContext current
  ; Cerrar solo el fork si está corriendo (nunca el original).
  nsExec::ExecToLog 'taskkill /IM norbanner-ft.exe /F'
  nsExec::ExecToLog 'taskkill /IM norbanner-ft-settings.exe /F'
  Sleep 500

  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${RELDIR}\norbanner-ft.exe"
  File "${RELDIR}\norbanner-ft-settings.exe"
  File "..\README-FT.md"
  File "..\LICENSE"
  SetOutPath "$INSTDIR\docs"
  File "..\docs\PLUGINS.md"

  ; Plugins incluidos junto al exe: son la fuente que el shell usa
  ; para actualizar las copias en APPDATA cuando traen versión mayor
  ; (conservando el config.json del usuario). Sin esto, actualizar el
  ; fork dejaba vivo el plugin viejo (pasó de ft.1 a ft.2).
  SetOverwrite on
  SetOutPath "$INSTDIR\plugins\agrupacionia"
  File "..\plugins\agrupacionia\manifest.json"
  File "..\plugins\agrupacionia\index.html"
  SetOutPath "$INSTDIR\plugins\pagina-web"
  File "..\plugins\pagina-web\manifest.json"
  File "..\plugins\pagina-web\index.html"
  SetOutPath "$INSTDIR\plugins\aplicacion"
  File "..\plugins\aplicacion\manifest.json"
  File "..\plugins\aplicacion\index.html"

  ; Sembrar en APPDATA solo si no existen (primera instalación); las
  ; actualizaciones de plugins incluidos las hace el shell por versión.
  SetOverwrite off
  SetOutPath "$APPDATA\NorbannerFtTonyMorony\plugins\agrupacionia"
  File "..\plugins\agrupacionia\manifest.json"
  File "..\plugins\agrupacionia\index.html"
  SetOutPath "$APPDATA\NorbannerFtTonyMorony\plugins\pagina-web"
  File "..\plugins\pagina-web\manifest.json"
  File "..\plugins\pagina-web\index.html"
  SetOutPath "$APPDATA\NorbannerFtTonyMorony\plugins\aplicacion"
  File "..\plugins\aplicacion\manifest.json"
  File "..\plugins\aplicacion\index.html"
  SetOverwrite on

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\NorbannerFtTonyMorony" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "DisplayIcon" "$INSTDIR\norbanner-ft.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony" "NoRepair" 1

  CreateDirectory "$SMPROGRAMS\${PRODUCT}"
  CreateShortcut "$SMPROGRAMS\${PRODUCT}\${PRODUCT}.lnk" "$INSTDIR\norbanner-ft.exe"
  CreateShortcut "$SMPROGRAMS\${PRODUCT}\Configuración.lnk" "$INSTDIR\norbanner-ft-settings.exe"
  CreateShortcut "$SMPROGRAMS\${PRODUCT}\Desinstalar.lnk" "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  nsExec::ExecToLog 'taskkill /IM norbanner-ft.exe /F'
  nsExec::ExecToLog 'taskkill /IM norbanner-ft-settings.exe /F'
  Sleep 500
  RMDir /r "$INSTDIR"
  RMDir /r "$SMPROGRAMS\${PRODUCT}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony"
  DeleteRegKey HKCU "Software\NorbannerFtTonyMorony"
  ; La configuración y los plugins en %APPDATA%\NorbannerFtTonyMorony se
  ; quedan, por si se reinstala. Bórralos a mano si quieres empezar de cero.
SectionEnd
