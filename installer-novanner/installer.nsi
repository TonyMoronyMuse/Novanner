; Instalador de Novanner by TonyMorony (proyecto aparte, basado en
; Norbanner de NobodyNot543, MIT).
;
; 0.8.8: vigilancia de SearchHost mientras el ajuste «Ventana Buscar apagada» siga aplicado (revisión cada 2 s, solo SearchHost.exe de SystemApps, nunca Explorer; Restaurar apaga la vigilancia; log buscar:).
; 0.8.7: Rendimiento > RAM, ventana Buscar de Windows (SearchHost) apagada reversible con candado: valores HKCU sin Policies + terminar solo SearchHost.exe al aplicar, sin renombrar/borrar archivos ni tocar Explorer/WSearch.
; 0.8.6: Rendimiento > RAM (inicio oculto curado y reversible: servicios de apps conocidas a Manual, Run/RunOnce y tareas, con deteccion real y restauracion exacta; nada se aplica solo).
; 0.8.5: autostart robusto (tarea de inicio de sesion + respaldo Run verificados y reparados al abrir Novanner, al abrir Configuracion y al instalar encima, respetando el apagado en Configuracion; estado visible en General; log en novanner.log).
; 0.8.4: la categoria auto-ocultable expandida gana clic/doble clic/hover/rueda/menu en toda su superficie sobre lo que tapa (pestanas colapsadas, widgets, iconos sueltos, otras cajas); el icono sobre la pestana tapada ya abre.
; 0.8.3: panel sin hueco al apagar tarjetas (encoge a lo visible, filas rellenan exacto, musica encoge o baja debajo).
; 0.8.2: panel reacomodado por tarjetas sin deformar ninguna al apagar otra, Configuracion oculta hasta pintar con el tema (sin destello), categoria expandida crece a las columnas elegidas mostrando todos los iconos.
; 0.8.1: metadatos completos en los 3 exe y verificacion de novanner.exe presente (Defender lo puso en cuarentena el 2026-12-22, falso positivo), acceso de Inicio con icono, menu contextual por categorias, submenu del menu contextual sigue a la fila bajo el cursor (Columnas/Fondo ya no se cruzan), columnas elegidas exactas en ambas orientaciones mostrando todos los iconos, categoria auto-ocultable no se expande mientras se arrastra, Configuracion abre ya con el tema activo sin destello.
; 0.8.0: boton web solo el circulo de verdad (layered, sin marco cuadrado), categorias que muestran todos los iconos al expandirse con pestana vertical/horizontal segun orientacion y scroll visible si no caben, Norbanner 0.2.23 integrado (logo llenar/completo + esquinas, burbuja con apps recien actualizadas) conservando el aspecto actual del logo por defecto, uptime del dashboard siempre entero.
; 0.7.9: Submenu Anadir widget uno a uno (propios + plugins), solo una categoria auto-ocultable expandida a la vez, orientacion horizontal/vertical y lado de expansion por categoria, boton de configuracion web solo el circulo.
; 0.7.8: Menu contextual (desactivadas abajo + entradas de Windows/otras apps) y categorias auto-ocultables overlay sin saltos.
; 0.7.7: menu contextual configurable, subpestanas en secciones largas y tecla Windows sin destello de Inicio.
; 0.7.6: modo ligero Auto/Ligero/Completo para PCs sin GPU dedicada o poco potentes.
; 0.7.4: fuera plugin AgrupacionIA + debloat/tweaks WinUtil/Win11Debloat/Sophia (MIT).
; 0.7.3: dialogo de confirmacion con el tema activo + Widgets solo TaskbarDa (sin directiva Dsh).
; 0.7.2: confirmacion centrada, Widgets por usuario e iconos sin huecos en Desinstalar.
; 0.7.0: arranque en dos tiempos (barra primero, widgets escalonados) + prioridad normal en autostart.
; 0.6.9: widgets web/HTML/Aplicacion ocultos tras su marcador en el editor (el enfocado ya no tapa la barra).
; 0.6.8: sin franja «Pagina web» (la pagina ocupa toda la tarjeta) + escritura fluida en widgets web.
; 0.6.7: tamano configurable del boton + fuente Rubik de Novanner en el panel web.
; 0.6.6: boton de configuracion + panel estilizado en el widget web (fuera hamburguesa y barra).
; 0.6.5: barra web suave con antialiasing + perfil Recomendado por Nova en Optimizar.
; 0.6.4: barra web con tema Novanner, brillo/volumen instantaneo, CPU ronda 2.
; 0.6.3: hamburguesa web siempre visible (ventana propia), brillo/volumen al instante, CPU.
; 0.6.2: barras web nativas y auditoria de CPU.
; 0.6.1: un solo entorno WebView2 (menos procesos), CPU en reposo, actualizaciones GitHub Releases.
; 0.6.0: editor de mira tipo Illustrator (lienzo, herramientas, nodos Bezier, SVG).
; 0.5.5: servicio de restauracion deshabilitado detectado y reparable + bat certificado corregido.
; 0.5.4: widgets web cargan de nuevo (regresion 0.5.3) + firma TonyMorony and Muse.
; 0.5.3: contenido fluido, dialogo propio con motivo del punto de restauracion, widgets web suspendidos al taparse.
; 0.5.2: Optimizar legible, menus adaptables, Configuracion recuerda posicion, perfiles aplican de verdad.
; 0.5.1: Norbanner 0.2.18 (sin splash) + botón hamburguesa en widget web.
; 0.4.1: canales de color de la mira (rojo ya no sale azul).
; 0.4.0: disenador de miras por capas + barrido de marca Novanner.
; 0.3.1: subpestanas Bear en Rendimiento/Gaming (Resumen..Ajustes,
; Memoria/Inicio/Procesos/Mi PC/Red) e icono de papelera por variante.
; 0.3.0: Norbanner 0.2.7 + Bear Performance 0.5.3 (perfiles, analisis,
; FPS ETW, mira), papelera y equis de miniatura arregladas.
; 0.2.0: Rendimiento/Gaming (motor basado en Bear Performance de Bear
; Client/Saayk, MIT) con helper elevado de lista cerrada.
; Reemplaza a Norbanner ft TonyMorony: primero toma TODA su configuracion
; (%APPDATA%\NorbannerFtTonyMorony y %LOCALAPPDATA%\NorbannerFtTonyMorony),
; la migra a las carpetas de Novanner y la verifica; SOLO despues borra el
; programa ft, sus accesos, su registro y su autostart. Si la migracion
; falla, el ft queda intacto. El Norbanner original NO se toca nunca:
; todos los nombres de aqui son exactos (novanner != norbanner).
; Por usuario, sin administrador. Al final ofrece ejecutar Novanner
; (casilla marcada; no debe correr a la vez que el original).
Unicode True
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define PRODUCT "Novanner by TonyMorony"
!define VERSION "0.8.8"
!define PUBLISHER "TonyMorony"
!define RELDIR "..\target\x86_64-pc-windows-msvc\release"

Name "${PRODUCT}"
OutFile "..\Novanner-by-TonyMorony_0.8.8_x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Novanner"
InstallDirRegKey HKCU "Software\NovannerByTonyMorony" "InstallDir"
VIProductVersion "0.8.8.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "Instalador de ${PRODUCT}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 TonyMorony"
VIAddVersionKey "InternalName" "Novanner-by-TonyMorony-setup"
VIAddVersionKey "OriginalFilename" "Novanner-by-TonyMorony_0.8.8_x64-setup.exe"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!define MUI_ICON "..\assets\brand\novanner.ico"
!define MUI_UNICON "..\assets\brand\novanner.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_TEXT "Novanner by TonyMorony quedo instalado.$\r$\n$\r$\nTomo tu configuracion de Norbanner ft TonyMorony (tema, widgets, plugins e instancias, con respaldo en %APPDATA%\Novanner\respaldo-migracion-ft) y reemplazo a esa app para que no tengas ambas. Tu Norbanner original no se toco.$\r$\n$\r$\nAntes de abrirlo, cierra el Norbanner original: los dos shells no deben correr a la vez (se pelean por la barra de tareas).$\r$\n$\r$\nTus plugins viven en %APPDATA%\Novanner\plugins y tu configuracion en %APPDATA%\Novanner\shell.json."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\novanner.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Ejecutar Novanner by TonyMorony"
; Sin MUI_FINISHPAGE_RUN_NOTCHECKED: la casilla va marcada por defecto.
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "Spanish"

Var OldInstallDir
Var OldAutostart
Var NovannerAutostart
Var MigrateResult

Section "Instalar"
  SetShellVarContext current

  ; Donde estaba el ft (registro propio; respaldo: ruta convencional).
  ReadRegStr $OldInstallDir HKCU "Software\NorbannerFtTonyMorony" "InstallDir"
  ${If} $OldInstallDir == ""
    StrCpy $OldInstallDir "$LOCALAPPDATA\Programs\NorbannerFtTonyMorony"
  ${EndIf}

  ; Script de migracion a una carpeta temporal.
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File "migrate-from-ft.ps1"

  ; Autostart del ft: se detecta ANTES de borrar nada suyo.
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\migrate-from-ft.ps1" -Phase DetectAutostart'
  Pop $OldAutostart
  ; 0 = estaba activado; 3 = no. Cualquier otro valor se trata como no.

  ; 0.8.5: ajuste de autostart propio de Novanner, ANTES de tocar
  ; nada: 0 = encendido, 4 = apagado a proposito en Configuracion
  ; (no se reactiva), 3 = sin ajuste previo.
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\migrate-from-ft.ps1" -Phase DetectNovannerAutostart'
  Pop $NovannerAutostart

  ; Cerrar solo el ft (y un Novanner previo si es reinstalacion).
  ; NUNCA norbanner.exe: ese es el original de Tony.
  nsExec::ExecToLog 'taskkill /IM norbanner-ft.exe /F'
  nsExec::ExecToLog 'taskkill /IM norbanner-ft-settings.exe /F'
  nsExec::ExecToLog 'taskkill /IM novanner.exe /F'
  nsExec::ExecToLog 'taskkill /IM novanner-settings.exe /F'
  nsExec::ExecToLog 'taskkill /IM novanner-performance-helper.exe /F'
  Sleep 800

  ; 1) Instalar Novanner.
  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "${RELDIR}\novanner.exe"
  File "${RELDIR}\novanner-settings.exe"
  File "${RELDIR}\novanner-performance-helper.exe"
  ; 0.8.1: el exe principal tiene que quedar presente tras
  ; instalar/actualizar. Si un antivirus lo pone en
  ; cuarentena durante la instalacion (paso el 2026-12-22
  ; con Windows Defender, falso positivo), se avisa claro
  ; en vez de dejar solo Configuracion/Desinstalar.
  ${IfNot} ${FileExists} "$INSTDIR\novanner.exe"
    MessageBox MB_ICONSTOP|MB_OK "Novanner no quedo instalado: falta novanner.exe en $INSTDIR.$\r$\n$\r$\nProbablemente Windows Defender u otro antivirus lo puso en cuarentena como falso positivo. Restauralo/permitelo en Seguridad de Windows > Proteccion contra virus > Historial de proteccion y vuelve a instalar encima; tu configuracion no se borro."
    Abort
  ${EndIf}
  File "..\README-NOVANNER.md"
  File "..\LICENSE"
  SetOutPath "$INSTDIR\docs"
  File "..\docs\PLUGINS.md"
  SetOutPath "$INSTDIR\tools"
  File "migrate-from-ft.ps1"

  ; Plugins incluidos junto al exe: el shell los sincroniza a APPDATA
  ; por version conservando el config.json del usuario.
  SetOverwrite on
  ; 0.7.4: el plugin incluido AgrupacionIA se retiro (pedido de
  ; Tony): fuera del payload y se borra su copia instalada y su
  ; carpeta en APPDATA (con sus instancias). La app AgrupacionIA
  ; standalone vive fuera de Novanner y no se toca.
  RMDir /r "$INSTDIR\plugins\agrupacionia"
  RMDir /r "$APPDATA\Novanner\plugins\agrupacionia"
  SetOutPath "$INSTDIR\plugins\pagina-web"
  File "..\plugins\pagina-web\manifest.json"
  File "..\plugins\pagina-web\index.html"
  SetOutPath "$INSTDIR\plugins\aplicacion"
  File "..\plugins\aplicacion\manifest.json"

  ; 2) Migrar la configuracion del ft y verificarla. Si falla, se aborta
  ;    SIN borrar el ft: Tony no pierde nada ni reconfigura.
  DetailPrint "Tomando tu configuracion de Norbanner ft TonyMorony..."
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\migrate-from-ft.ps1" -Phase Migrate -OldConfig "$APPDATA\NorbannerFtTonyMorony" -NewConfig "$APPDATA\Novanner" -OldLocal "$LOCALAPPDATA\NorbannerFtTonyMorony" -NewLocal "$LOCALAPPDATA\Novanner"'
  Pop $MigrateResult
  ${If} $MigrateResult != 0
    MessageBox MB_ICONSTOP|MB_OK "No se pudo tomar tu configuracion de Norbanner ft TonyMorony (codigo $MigrateResult).$\r$\n$\r$\nNo se borro nada del ft: sigue instalado como estaba. Novanner quedo instalado pero sin tu configuracion; al abrirlo intentara migrarla de nuevo."
    Abort
  ${EndIf}
  DetailPrint "Configuracion tomada y verificada."
  ; 0.7.4: la migracion pudo traer el plugin retirado desde el ft;
  ; fuera otra vez (solo esa carpeta).
  RMDir /r "$APPDATA\Novanner\plugins\agrupacionia"

  ; Sembrar plugins incluidos en APPDATA solo si no existen (la
  ; migracion ya trajo los tuyos; esto cubre instalacion limpia).
  SetOverwrite off
  SetOutPath "$APPDATA\Novanner\plugins\pagina-web"
  File "..\plugins\pagina-web\manifest.json"
  File "..\plugins\pagina-web\index.html"
  SetOutPath "$APPDATA\Novanner\plugins\aplicacion"
  File "..\plugins\aplicacion\manifest.json"
  SetOverwrite on

  ; Registro y accesos de Novanner.
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\NovannerByTonyMorony" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "DisplayIcon" "$INSTDIR\novanner.exe"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony" "NoRepair" 1

  ; Accesos del menu Inicio: la app, Configuracion y
  ; Desinstalar. El de la app lleva su icono explicito
  ; (0.8.1: Defender tambien se llevo este acceso en la
  ; cuarentena; Configuracion lo repara si falta al abrir).
  CreateDirectory "$SMPROGRAMS\${PRODUCT}"
  CreateShortcut "$SMPROGRAMS\${PRODUCT}\${PRODUCT}.lnk" "$INSTDIR\novanner.exe" "" "$INSTDIR\novanner.exe" 0
  CreateShortcut "$SMPROGRAMS\${PRODUCT}\Configuración.lnk" "$INSTDIR\novanner-settings.exe" "" "$INSTDIR\novanner-settings.exe" 0
  CreateShortcut "$SMPROGRAMS\${PRODUCT}\Desinstalar.lnk" "$INSTDIR\uninstall.exe"

  ; 0.8.5 autostart robusto al instalar encima: el propio exe deja
  ; tarea de inicio de sesion + respaldo Run correctos (ruta de
  ; $INSTDIR, prioridad normal, sin retraso) si el ajuste estaba
  ; encendido o se hereda del ft. Si Tony lo apago en Configuracion
  ; (codigo 4) se respeta y solo se retiran registros residuales.
  ; Sin ajuste previo ni ft no se activa solo. Instalar encima no
  ; borra config/plugins/historial/presets/instancias/sesiones.
  ${If} $NovannerAutostart == 4
    ExecWait '"$INSTDIR\novanner.exe" --autostart off' $0
    ${If} $0 != 0
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Novanner by TonyMorony"
      WriteRegDWORD HKCU "Software\NovannerByTonyMorony" "Autostart" 0
    ${EndIf}
  ${Else}
    ${If} $NovannerAutostart == 0
    ${OrIf} $OldAutostart == 0
      ExecWait '"$INSTDIR\novanner.exe" --autostart on' $0
      ${If} $0 != 0
        DetailPrint "No se pudo registrar la tarea de inicio; queda el respaldo Run."
        WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Novanner by TonyMorony" '"$INSTDIR\novanner.exe" --inicio-automatico'
        WriteRegDWORD HKCU "Software\NovannerByTonyMorony" "Autostart" 1
      ${EndIf}
    ${EndIf}
  ${EndIf}

  ; 3) SOLO AHORA, con la migracion verificada, se reemplaza el ft.
  DetailPrint "Reemplazando Norbanner ft TonyMorony..."
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$PLUGINSDIR\migrate-from-ft.ps1" -Phase RemoveFt'
  Pop $0
  ; Programa ft: solo si esa carpeta contiene de verdad el exe del ft
  ; (proteccion contra un registro que apuntara a otro sitio).
  ${If} $OldInstallDir != $INSTDIR
  ${AndIf} ${FileExists} "$OldInstallDir\norbanner-ft.exe"
    RMDir /r "$OldInstallDir"
  ${EndIf}
  RMDir /r "$SMPROGRAMS\Norbanner ft TonyMorony"
  Delete "$DESKTOP\Norbanner ft TonyMorony.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NorbannerFtTonyMorony"
  DeleteRegKey HKCU "Software\NorbannerFtTonyMorony"
  ; Carpetas de datos del ft: ya viven en Novanner (con respaldo dentro).
  RMDir /r "$APPDATA\NorbannerFtTonyMorony"
  RMDir /r "$LOCALAPPDATA\NorbannerFtTonyMorony"

  ; 0.6.1: instalacion silenciosa (actualizacion desde la app): no hay
  ; pagina final con casilla, asi que el shell se vuelve a abrir aqui.
  ${If} ${Silent}
    Exec '"$INSTDIR\novanner.exe"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  nsExec::ExecToLog 'taskkill /IM novanner.exe /F'
  nsExec::ExecToLog 'taskkill /IM novanner-settings.exe /F'
  nsExec::ExecToLog 'taskkill /IM novanner-performance-helper.exe /F'
  Sleep 500
  ; Tareas programadas y entrada Run propias (script instalado en tools).
  nsExec::ExecToLog 'powershell -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\tools\migrate-from-ft.ps1" -Phase RemoveNovannerTasks'
  Pop $0
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Novanner by TonyMorony"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Novanner by TonyMorony"
  RMDir /r "$INSTDIR"
  RMDir /r "$SMPROGRAMS\${PRODUCT}"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\NovannerByTonyMorony"
  DeleteRegKey HKCU "Software\NovannerByTonyMorony"
  ; La configuracion y los plugins en %APPDATA%\Novanner se quedan, por
  ; si se reinstala. Borralos a mano si quieres empezar de cero.
SectionEnd
