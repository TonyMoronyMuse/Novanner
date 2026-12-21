# Novanner by TonyMorony

Shell de escritorio para Windows estilo Caelestia — marco alrededor de la
pantalla, barra vertical, paneles, escritorio propio con widgets y plugins
web/nativos — con la identidad de TonyMorony: la **V** azul eléctrico de
Nova Vega y el punto rojo de Tony.

**Descargas:** [Releases](https://github.com/TonyMoronyMuse/Novanner/releases)
— instalador firmado; la propia app busca actualizaciones ahí, verifica el
SHA-256 y la firma antes de instalar encima, sin borrar tu configuración.
SmartScreen puede avisar en la primera ejecución (certificado autofirmado):
clic derecho en el instalador → Propiedades → **Desbloquear**.

## Basado en

- **[Norbanner](https://github.com/NobodyNot543/Norbanner)** de
  NobodyNot543 (licencia MIT, atribución en `LICENSE`). Novanner es un
  proyecto aparte: no es el Norbanner original ni lo reemplaza.
- **Rendimiento / Gaming** está basado en
  **[Bear Performance](https://github.com/Saayk/bear-performance)** de Bear
  Client y Saayk (licencia MIT, atribución en
  `crates/novanner-performance/LICENSE-BEAR`), integrado desde el código
  fuente revisado: sin autoactualización de Bear, sin cuentas, sin
  telemetría. El shell no corre como administrador; un helper separado
  (`novanner-performance-helper.exe`) pide UAC solo al aplicar, restaurar,
  limpiar o activar Game Boost, y solo acepta comandos de una lista
  cerrada. El historial de cambios se guarda antes de escribir ningún
  valor, para poder restaurar el estado anterior.

## Destacado

- Marco y barra por monitor, con ocultación en pantalla completa.
- Widgets de página web y de aplicación, plugins HTML/nativos, un solo
  entorno WebView2 compartido.
- Rendimiento/Gaming: perfiles de optimización reversibles, FPS (ETW, sin
  inyección), editor de mira tipo Illustrator por capas con pluma Bézier,
  limpieza, memoria, inicio, procesos y punto de restauración reparable.
- Configuración en `%APPDATA%\Novanner`; programa en
  `%LOCALAPPDATA%\Programs\Novanner`.

Detalle histórico en `README-NOVANNER.md`.
