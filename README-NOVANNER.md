# Novanner by TonyMorony

Shell de escritorio para Windows estilo Caelestia — marco alrededor de la
pantalla, barra vertical, paneles, escritorio propio con widgets y plugins
web/nativos — con la identidad de TonyMorony: la **V** azul eléctrico de
Nova Vega y el punto rojo de Tony.

**Basado en [Norbanner](https://github.com/NobodyNot543/Norbanner) de
NobodyNot543** (licencia MIT, atribución conservada en `LICENSE` y en los
créditos de Configuración → Acerca de). Novanner es un proyecto aparte:
no es el Norbanner original ni lo reemplaza.

**Rendimiento / Gaming (0.2.0)** está basado en
[Bear Performance](https://github.com/Saayk/bear-performance) de Bear
Client y Saayk (licencia MIT, atribución en
`crates/novanner-performance/LICENSE-BEAR` y en Acerca de), integrado
desde el código fuente revisado: sin autoactualización, sin cuentas, sin
telemetría y sin red. El shell no corre como administrador; un helper
separado (`novanner-performance-helper.exe`) pide UAC solo al aplicar,
restaurar, limpiar o activar Game Boost, y solo acepta comandos de una
lista cerrada. El historial se guarda en
`%APPDATA%\Novanner\performance\performance.sqlite` antes de escribir
ningún valor.

## Qué trae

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

## Compilar (desde Linux, cross a Windows)

```sh
# Requiere: cargo-xwin, llvm-rc en el PATH, mingw-w64 (windres/ar), pnpm, makensis
export PATH="$HOME/.cargo/bin:$PATH"
cd apps/settings && pnpm install && pnpm build && cd ../..
cargo xwin build --release -p novanner -p novanner-settings -p novanner-performance \
  --target x86_64-pc-windows-msvc
makensis installer-novanner/installer.nsi
```

Genera `Novanner-by-TonyMorony_0.2.0_x64-setup.exe` en la raíz, sin
firmar (SmartScreen puede avisar).

## Licencia

MIT. Ver `LICENSE`. El código base es de NobodyNot543 y contribuyentes
de Norbanner; los plugins, la mascota, el tema Nova y el renombre a
Novanner son de TonyMorony.
