# Novanner by TonyMorony

Shell de escritorio para Windows estilo Caelestia — marco alrededor de la
pantalla, barra vertical, paneles, escritorio propio con widgets y plugins
web/nativos — con la identidad de TonyMorony: la **V** azul eléctrico de
Nova Vega y el punto rojo de Tony.

**Basado en [Norbanner](https://github.com/NobodyNot543/Norbanner) 0.2.23
de NobodyNot543** (licencia MIT, atribución conservada en `LICENSE` y en los
créditos de Configuración → Acerca de). Novanner es un proyecto aparte:
no es el Norbanner original ni lo reemplaza.

**Rendimiento / Gaming** está basado en
[Bear Performance](https://github.com/Saayk/bear-performance) 0.5.3 de Bear
Client y Saayk (licencia MIT, atribución en
`crates/novanner-performance/LICENSE-BEAR` y en Acerca de), integrado
desde el código fuente revisado: sin autoactualización, sin cuentas, sin
telemetría y sin red. El shell no corre como administrador; un helper
separado (`novanner-performance-helper.exe`) pide UAC solo al aplicar,
restaurar, limpiar o activar Game Boost, y solo acepta comandos de una
lista cerrada. El historial se guarda en
`%APPDATA%\Novanner\performance\performance.sqlite` antes de escribir
ningún valor.

## Qué trae la 0.3.0

- **Norbanner 0.2.17**: Win+1…9 sin congelar, esquina superior derecha
  cierra maximizadas, sliders de borde con reposo, Win sin flash de
  Inicio, centro de control que cierra al salir el puntero, Configuración
  cristal oscuro con brillo del tema, Star Play HUD/TV antigua, sin
  iconos dobles en el escritorio (los de Windows se ocultan guardando su
  estado en `%LOCALAPPDATA%\Novanner\desktop-icons-original` y vuelven al
  cerrar, también tras un cierre inesperado), cambio de ventana que
  insiste y esquinas maximizadas que siguen la curva del marco.
- **Bear Performance 0.5.3**: perfiles (4 generales + 12 por juego, con
  consejos y su fuente como texto), análisis de tu PC, explicaciones
  completas por tweak, cautelas de portátil/anti-cheat, DSCP opt-in
  (apagado por defecto), añadir juegos (.exe/.lnk/carpeta, arrastrar y
  soltar, app abierta), botón «Apagar Gaming» y el arreglo SCM
  (`sc.exe config`) para claves de servicio protegidas. Sin
  actualizador, sin Discord/Bear Client, sin descargas ni lanzamiento
  por launcher. La Integridad de memoria (VBS/HVCI) nunca va en un
  perfil: solo individual con candado.
- **Contador de FPS** (ETW, sin inyección; un UAC al activar) y **mira**
  (crosshair), ambos apagados por defecto, dibujados por el shell.
- **Papelera**: vaciar desde su menú con `SHEmptyRecycleBinW` y el icono
  vacía/llena se actualiza en vivo (caché GPU invalidada).
- **Equis de miniatura**: visible a la derecha, centrada en vertical, en
  los tres modos de vista previa.


Todo lo que traía Norbanner ft TonyMorony hasta su ft.17: plugins web
(HTML/JS en tarjetas WebView2), plugin *Aplicación* nativo, página web
viva con enlaces y descargas, mascota del panel, tema Nova, Hibernar,
renombrar categorías, selector de vista previa de la barra y la pestaña
**Plugins de Novanner** (agregar desde zip/carpeta, exportar, instancias
independientes).

El puente de plugins es `window.Novanner`, con alias `window.NorbannerFt`
para que los plugins creados para el ft sigan funcionando. Ver
`docs/PLUGINS.md`.

## Instalación y migración

El instalador es por usuario, sin administrador, y **reemplaza a
Norbanner ft TonyMorony** en este orden:

1. Cierra el ft (nunca el Norbanner original).
2. Instala Novanner en `%LOCALAPPDATA%\Programs\Novanner`.
3. Toma toda la configuración del ft
   (`%APPDATA%\NorbannerFtTonyMorony` y
   `%LOCALAPPDATA%\NorbannerFtTonyMorony`: tema, widgets, plugins,
   instancias y perfiles WebView2), la migra a `%APPDATA%\Novanner` y
   `%LOCALAPPDATA%\Novanner`, guarda un respaldo de la config crítica en
   `%APPDATA%\Novanner\respaldo-migracion-ft` y verifica que todo llegó.
   Si la migración falla, aborta **sin borrar el ft**.
4. Solo tras verificar, borra el programa ft, sus accesos directos, su
   registro y su autostart. Si el ft iniciaba con Windows, Novanner
   hereda ese autostart.
5. El Norbanner original no se toca en ningún paso.

Como red de seguridad, si al primer arranque Novanner no tiene
configuración pero el ft sí, la propia app la migra antes de crear una
nueva. Nada de reconfigurar.

No corras Novanner y el Norbanner original a la vez: se pelean por la
barra de tareas. Cierra uno antes de abrir el otro.

## Inicio automático con Windows (0.8.5)

Si «Iniciar con Windows» está encendido en Configuración › General,
Novanner arranca con **dos** registros: una tarea programada de inicio
de sesión (prioridad normal, sin retraso) y una entrada Run de
respaldo, ambas apuntando a
`%LOCALAPPDATA%\Programs\Novanner\novanner.exe`. Al abrir Novanner,
al abrir Configuración y al instalar encima, ambos se verifican y se
reparan si faltan, están deshabilitados, apuntan a otra ruta o tienen
prioridad baja (por ejemplo tras una cuarentena de Defender). El
estado y la última reparación se ven en Configuración › General, y el
diagnóstico queda en `%LOCALAPPDATA%\Novanner\novanner.log`. Si lo
apagas en Configuración, no se reactiva solo: ese ajuste manda.

## Si Windows Defender pone Novanner en cuarentena

Pasó el 2026-12-22: Defender se llevó `novanner.exe`, su acceso
de Inicio, la tarea de autostart y el registro de desinstalación
como «Caballo de Troya» grave. Es un falso positivo heurístico
probable: Novanner es un shell que oculta la barra de Windows,
usa un hook global de teclado (tecla Windows), arranca con la
sesión (tarea programada transparente, con autor y descripción,
sin privilegios) y va firmado con un certificado autofirmado
sin reputación. El código es abierto (este repo, MIT) y ningún
cleanup de Novanner borra su propio exe: solo el desinstalador
borra la carpeta del programa, y la configuración en
`%APPDATA%\Novanner` se queda.

Qué hacer: Seguridad de Windows › Protección contra virus y
amenazas › Historial de protección › restaurar/permitir
`novanner.exe` (y el acceso de Inicio si sigue faltando;
Configuración lo recrea al abrir si el exe existe), o reinstalar
encima, que no borra tu configuración. Desde la 0.8.1 los tres
ejecutables llevan metadatos completos y el instalador avisa si
un antivirus se lleva el exe durante la instalación, pero eso
no garantiza que Defender no lo repita: la solución de fondo es
reputación o un certificado de firma de pago. SmartScreen
seguirá diciendo «Editor desconocido» por la firma autofirmada.

## Compilar (desde Linux, cross a Windows)

```sh
# Requiere: cargo-xwin, llvm-rc en el PATH, mingw-w64 (windres/ar), pnpm, makensis
export PATH="$HOME/.cargo/bin:$PATH"
cd apps/settings && pnpm install && pnpm build && cd ../..
cargo xwin build --release -p novanner -p novanner-settings -p novanner-performance \
  --target x86_64-pc-windows-msvc
makensis installer-novanner/installer.nsi
```

Genera `Novanner-by-TonyMorony_0.3.0_x64-setup.exe` en la raíz, sin
firmar (SmartScreen puede avisar).

## Licencia

MIT. Ver `LICENSE`. El código base es de NobodyNot543 y contribuyentes
de Norbanner; los plugins, la mascota, el tema Nova y el renombre a
Novanner son de TonyMorony.
