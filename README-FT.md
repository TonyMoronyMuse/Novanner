# Norbanner ft TonyMorony

Fork de [Norbanner](https://github.com/NobodyNot543/Norbanner) (licencia MIT,
ver `LICENSE`) con **plugins web**: widgets de escritorio hechos con HTML/JS
que se sueltan en una carpeta y aparecen en el escritorio, sin recompilar.

Versión del fork: **0.2.3+ft.17** (base Norbanner 0.2.3, fusionada el 2026-12-17 con aprobación de Tony).

## Convivencia con el Norbanner original

El fork se instala **junto** al original, sin tocarlo:

| | Original | Fork ft TonyMorony |
|---|---|---|
| Ejecutables | `norbanner.exe`, `norbanner-settings.exe` | `norbanner-ft.exe`, `norbanner-ft-settings.exe` |
| Carpeta de instalación | `%LOCALAPPDATA%\Programs\Norbanner` | `%LOCALAPPDATA%\Programs\NorbannerFtTonyMorony` |
| Configuración | `%APPDATA%\Norbanner\shell.json` | `%APPDATA%\NorbannerFtTonyMorony\shell.json` |
| Plugins | — | `%APPDATA%\NorbannerFtTonyMorony\plugins\` |
| Mutex / IPC / autostart | propios del original | propios del fork (`NorbannerFtTonyMorony.*`) |

⚠️ **No corras los dos shells a la vez.** Ambos reemplazan la barra de
tareas y reservan el área de trabajo; si los dos corren se pelean por el
escritorio. Cierra el original antes de abrir el fork (y viceversa). El
instalador del fork **no** activa el arranque con Windows ni lo lanza solo:
eso lo decides tú en Configuración.

El fork no se actualiza solo desde el repositorio original (el actualizador
está desactivado a propósito, para que nunca se "actualice" a la versión sin
plugins). Las versiones nuevas del fork se instalan encima con su instalador.

## Qué trae de nuevo

- **Plugins web** como widgets del escritorio: carpeta con `manifest.json` +
  `index.html`, renderizados en WebView2 dentro de la tarjeta, con el tema
  del shell inyectado (`window.NorbannerFt.tema`), config persistente por
  plugin y permisos declarados (`lanzar-app`, `leer-archivo`,
  `escribir-archivo` con rutas acotadas). Guía completa en
  [`docs/PLUGINS.md`](docs/PLUGINS.md).
- **Plugins incluidos**: *AgrupacionIA* (botones por IA desde el `sitios.json`
  de AgrupacionIA, clic abre la app en esa pestaña), *Página web* (enlace
  configurable con vista viva y zoom; viene con Pendientes DDG) y
  *Aplicación* (ft.11, abajo).
- **Plugins tipo `web`** (ft.2): el HTML del plugin es solo la barra de
  controles y el shell carga la página en su propio WebView2, como
  navegación principal y **sin iframe**, así muse.ai y demás sitios que
  bloquean marcos (`X-Frame-Options`) cargan de verdad, con sesión
  persistente en `%APPDATA%\NorbannerFtTonyMorony\webview\<plugin>\`
  (el login se mantiene entre reinicios) y zoom real de WebView2. La
  barra de *Página web* se puede **ocultar** con el botón del ojo: queda
  una franja fina arriba y la barra reaparece al pasar el puntero por
  ella; la página ocupa toda la tarjeta y la franja nativa de agarre
  sigue moviendo el widget. La cabecera de *AgrupacionIA* no se oculta:
  es parte de su HTML, no una barra de controles.
- **Instancias independientes** (ft.4): cada tarjeta de un plugin tiene
  su propia configuración (`instancias\<instancia>.json`), así puedes
  tener varios *Página web* con enlaces distintos sin que se enlacen.
  La sesión (login) sigue compartida por plugin.
- **Vista previa de apps abiertas a tu gusto** (ft.4): en Configuración
  → Barra eliges miniatura y texto, solo texto o solo miniatura.
- **Pestaña Plugins ft** (ft.4) en Configuración: activar/desactivar
  plugins, agregar tarjetas y abrir la carpeta, en su propia pestaña.
  No confundir con la página **Plugins** del original (0.1.95), que
  instala programas externos para el lanzador: conviven, cada una en su
  pestaña.
- **Agregar plugins sin actualizar el programa** (ft.5): en
  Configuración → Plugins ft, *Agregar plugin…* instala un plugin widget
  desde un `.zip` (manifest en la raíz o en una carpeta raíz única) o
  *Desde una carpeta…*, validando el manifest y mostrando sus permisos
  antes de instalar; si ya existe se actualiza conservando la
  configuración de sus tarjetas, y carga en caliente sin reiniciar.
  Cada plugin también se puede **Exportar** a un `.zip` compartible
  (sin su configuración). Formato del paquete en `docs/PLUGINS.md` §8.
- **Renombrar grupos de categorías** (ft.5; ft.6 lo pasó a diálogo nativo, ft.7 arregló el crash de ese diálogo y la persistencia, y ft.8 lo vistió con el estilo del shell): clic
  derecho en un grupo del escritorio (su título o su caja) o en una
  tarjeta de categoría del lanzador → *Renombrar* abre una tarjeta
  redondeada como los menús, con los colores del tema activo y el
  nombre actual seleccionado; Enter guarda en
  `desktop.groupNames` (`shell.json`) y Esc cancela. Vaciar el nombre
  y confirmar restaura la etiqueta original. (El flujo de ft.5 por el
  lanzador no funcionaba en la PC de Tony.)
- **Hibernar** (ft.6): botón en el menú de sesión junto a suspender,
  como en Windows normal, y comando `>hibernate` en el lanzador. Si
  Windows tiene la hibernación apagada (`powercfg /hibernate on` la
  enciende), el botón se ve atenuado.
- **Upstream 0.1.95 fusionado** (ft.5, aprobado por Tony): cristal
  líquido en todo el shell, página Plugins del original (programas),
  tres fondos de barra/marco, apartado de archivos en el panel superior
  y batería cargando limpia, conservando plugins, tema, mascota y
  convivencia.
- **Plugin Aplicación** (ft.11; **100 % nativo desde ft.15**): una
  aplicación instalada viviendo en una tarjeta del escritorio, sin
  navegador: nada de HTML ni WebView2 (en ft.14 el panel web salía
  negro con menú de navegador y Tony lo cortó de raíz). Sin app, la
  tarjeta muestra al instante el **selector nativo** (buscador, lista
  del menú Inicio con las posibles incompatibles —Store/UWP,
  administrador— tras *Mostrar posibles incompatibles*, *Elegir un
  ejecutable…*); con app, **barra nativa ocultable** (botón *Ocultar*;
  queda una franja que al pasar el puntero la revela y al clic la
  fija) con nombre, modo Auto/Interactiva/Vista viva, *Cambiar*,
  *Normal*/*Volver* y *Cerrar* confirmado, más menú nativo con clic
  derecho (incluye *Quitar tarjeta*). Sin zoom (ft.16: solo alejaba
  la ventana): la app se **ajusta exactamente a la tarjeta** y al
  redimensionarla se reajusta. La app queda **interactiva** dentro de
  la tarjeta — ventana real incrustada, clic y teclado de verdad — y
  si se resiste (Store/UWP, administrador, ventana recreada) pasa
  sola a **vista viva** (miniatura DWM ajustada con proporción; clic
  la trae al frente). Cada tarjeta guarda su app, modo y barra. Cerrar la tarjeta o el shell **restaura** la app
  al escritorio, nunca la mata. Tipo de plugin `"app"` con permiso
  `incrustar-app` (ver `docs/PLUGINS.md` §3.2).
- **Icono de la Papelera en vivo** (ft.11): refleja vacía vs llena al
  momento (consulta por segundo, variantes cacheadas por separado),
  sin reiniciar el shell.
- **Selector de *Aplicación* siempre visible y esquinas redondeadas**
  (ft.12): la tarjeta sin app muestra el panel selector desde el HTML
  estático, con error visible y botón *Reintentar* si el puente o la
  lista de apps fallan (nunca una tarjeta oscura vacía), y el overlay
  de los plugins se recorta a la forma redondeada de la tarjeta con
  el radio del tema, así las esquinas cuadradas del contenido web ya
  no sobresalen.
- **Tema Nova por defecto**: azul eléctrico `#00BFFF` vibrante oscuro,
  widgets a la derecha, mascota Nova en el dashboard.
- **La mascota del dashboard ahora sí se dibuja** (en el original se cargaba
  el GIF y avanzaba el tick, pero nadie pintaba el frame).

## Cómo se usa un plugin

1. En Configuración → **Plugins ft**: lista de instalados con
   activar/desactivar, botón *Agregar al escritorio* (cada tarjeta es
   una instancia independiente) y *Abrir carpeta de plugins*.
2. O en el editor del escritorio (clic derecho → editar): la barra inferior
   trae un chip por cada plugin instalado.
3. La tarjeta se mueve arrastrando su **franja superior** (donde va el nombre
   con el punto rojo); el resto es la página del plugin, clicable de verdad.
   Redimensionar y quitar: en el editor del escritorio, como cualquier widget.
4. Para crear uno: suelta tu carpeta en
   `%APPDATA%\NorbannerFtTonyMorony\plugins\` y aparece en la lista sin
   reiniciar. Editar sus archivos recarga la tarjeta sola.

## Compilar (desde Linux, cross a Windows)

```sh
# Requiere: cargo-xwin, llvm-rc en el PATH, mingw-w64 (windres/ar), pnpm, makensis
# (makensis no sobrevive reemplazos de VM: dpkg -i ../tools/nsis*.deb)
export PATH="$HOME/.cargo/bin:$PATH"   # + la carpeta con llvm-rc
cd apps/settings && pnpm install && pnpm build && cd ../..
cargo xwin build --release -p norbanner-ft -p norbanner-ft-settings \
  --target x86_64-pc-windows-msvc
makensis installer-ft/installer.nsi   # genera el instalador en la raíz
```

El instalador es por usuario, sin firma (SmartScreen puede avisar), instala
en `%LOCALAPPDATA%\Programs\NorbannerFtTonyMorony`, siembra los plugins
incluidos en `%APPDATA%\NorbannerFtTonyMorony\plugins\` si no existen, y crea
acceso en el menú Inicio. Los plugins incluidos también viajan junto al exe
(`plugins\` en la carpeta de instalación): al arrancar, el shell compara su
versión con la instalada en APPDATA y, si la incluida es mayor, actualiza el
plugin conservando tu `config.json` (URL, zoom, barra). Tus plugins propios
nunca se tocan. (En ft.2 esto no existía y el plugin viejo de ft.1, con
iframe, sobrevivió a la actualización; ft.3 lo corrige.)

## Sincronización con el Norbanner original (regla de Tony)

Antes de cada cambio del fork se revisa el repo original
(github.com/NobodyNot543/Norbanner) y **se le dice a Tony qué cambios trae**
la versión nueva; solo con su aprobación se fusionan en el fork, resolviendo
conflictos con plugins/mascota/branding, y la base de versión sube en
consecuencia (p. ej. `0.1.94+ft.N`).

- **Fusionado hasta 0.2.0 en ft.9** (2026-12-17): Tony aprobó
  expresamente fusionar 0.1.97→0.2.0 (profundidad como interruptor,
  fecha movible, centro de control con temporizador, fondos
  vídeo/GIF/Wallpaper Engine, galería `>wallpaper`, atajos propios,
  finalizar tarea, carpetas de cristal), incluida la 0.1.97 que el
  2026-12-16 había dejado en espera tras un aviso de seguridad.
  Conflictos: centro de control (Hibernar quedó como quinto botón,
  atenuado si Windows lo tiene apagado), Settings reorganizado
  (Plugins ft sigue en la navegación), inspector nuevo (`DeskView`
  volvió a ser `Copy`; los plugins viajan en `DeskExtras`), comandos
  del lanzador (`>grupo` y `>hibernate` en el catálogo nuevo).
- Base actual: **0.2.0**. Antes: 0.1.96 (reloj detrás del sujeto del wallpaper, aprobado por Tony y fusionado en ft.7). Antes: 0.1.95 + `e0e0d9b` (rendimiento con música, aprobado por Tony e incluido en ft.6). Antes: 0.1.95, commit `7ce11be` (2026-12-16), fusionada en ft.5 con aprobación de Tony conservando plugins, tema Nova, branding, convivencia y la mascota. Conflictos: la página Plugins upstream chocaba con nuestra pestaña Plugins ft (sección y claves i18n renombradas a `pluginsft`/`pluginsFt*`; la upstream queda como **Plugins**) y el `variant` por defecto se quedó en `vibrant` (tema Nova).
- Revisado de nuevo 2026-12-16 para ft.4: upstream sigue en **0.1.94**
  (`f337342`), sin commits nuevos; nada que fusionar.
- Revisado 2026-12-16: upstream va en **0.1.94** (commit `f337342`,
  2026-12-16) — idioma del teclado en la barra + Win+Espacio, tecla Windows
  abre el lanzador sobre apps de administrador, carpetas de apps como
  galería, arrastrar del escritorio a carpetas, volumen/brillo al lado
  opuesto, y **quita la mascota de la barra** (ojo: choca con nuestra
  mascota del dashboard, hay que resolverlo al fusionar).
  Aprobado por Tony el 2026-12-16 y fusionado en ft.3; la mascota se conservó (plumbing restaurado tras la eliminación upstream).

## Atribución

Norbanner es obra de sus contribuidores (y de Muelle, el proyecto en el que
se basa), bajo licencia MIT. Este fork conserva el `LICENSE` original y
agrega los cambios descritos arriba. La mascota y el logo Nova son de
TonyMorony / Nova Vega.
