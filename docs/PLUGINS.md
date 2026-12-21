# Plugins web de Novanner by TonyMorony

**Novanner by TonyMorony** está basado en [Norbanner](https://github.com/NobodyNot543/Norbanner)
(MIT) que añade algo que el original no tiene: **plugins web**. Un plugin es una
carpeta con un `manifest.json` y un `index.html` que se renderiza con WebView2
dentro de una tarjeta (widget) del escritorio. Sin compilar nada, sin DLL,
sin frameworks: HTML, CSS y JavaScript normales.

El host inyecta un objeto `window.Novanner` (con alias `window.NorbannerFt` para plugins migrados del ft) con el tema actual del shell,
una config persistente por instancia y unas pocas funciones del sistema
(abrir URLs, lanzar apps, leer/escribir archivos), estas últimas protegidas
por permisos declarados en el manifest.

Plugins incluidos de serie:

| Plugin | Carpeta | Tamaño | Permisos | Qué hace |
|---|---|---|---|---|
| **AgrupacionIA** | `plugins/agrupacionia/` | 340×220 | `lanzar-app`, `leer-archivo`, `escribir-archivo` | Botones con favicon para cada IA de AgrupacionIA; lee `sitios.json` y abre la app en la pestaña elegida. |
| **Página web** | `plugins/pagina-web/` | 420×520 | — | Una página viva en la tarjeta (por defecto Pendientes DDG), cargada por el shell sin iframe, con barra de dirección ocultable, recarga y zoom. |
| **Aplicación** | `plugins/aplicacion/` | 460×520 | `incrustar-app`, `lanzar-app` | Una app instalada en la tarjeta: interactiva (ventana real incrustada, clic/teclado, zoom 50–200 %) o vista viva si la app se resiste (ver §3.2). |

---

## 1. Estructura de un plugin

Cada plugin instalado vive en su propia carpeta:

```
%APPDATA%\Novanner\plugins\
└── mi-plugin\
    ├── manifest.json     ← obligatorio: describe el plugin
    ├── index.html        ← obligatorio: la interfaz (o el nombre que diga "entrada")
    ├── estilos.css       ← opcional
    ├── script.js         ← opcional
    └── icono.png         ← opcional, lo que necesites
```

- El nombre de la carpeta debe coincidir con el `id` del manifest.
- Puedes repartir el código en varios archivos locales (CSS, JS, imágenes)
  y referenciarlos con rutas relativas desde el HTML.
- Evita dependencias externas (CDN, fuentes remotas…): el plugin debe
  funcionar sin red salvo que su función sea precisamente mostrar algo de
  internet (como los favicons del plugin AgrupacionIA).

## 2. `manifest.json` campo a campo

```json
{
  "id": "mi-plugin",
  "nombre": "Mi plugin",
  "descripcion": "Qué hace, en una o dos frases.",
  "version": "1.0.0",
  "autor": "Tu nombre",
  "ancho": 340,
  "alto": 220,
  "entrada": "index.html",
  "permisos": [],
  "rutasPermitidas": []
}
```

| Campo | Tipo | Obligatorio | Descripción |
|---|---|---|---|
| `id` | string | Sí | Identificador único, en minúsculas y sin espacios (`a-z`, `0-9`, `-`). Debe coincidir con el nombre de la carpeta.  |
| `nombre` | string | Sí | Nombre visible en la lista de widgets de Configuración. |
| `descripcion` | string | No | Frase corta que explica qué hace el plugin. |
| `version` | string | No | Versión del plugin, p. ej. `"1.0.0"`. |
| `autor` | string | No | Quién lo hizo. |
| `ancho` | número | Sí | Ancho inicial de la tarjeta, en píxeles. |
| `alto` | número | Sí | Alto inicial de la tarjeta, en píxeles. |
| `entrada` | string | Sí (excepto `tipo:"app"`) | Archivo HTML principal. En `tipo:"app"` va vacío: es nativo, sin HTML. |
| `permisos` | string[] | No | Permisos que pide el plugin (ver §5). Sin permiso, la función correspondiente rechaza la promesa. Pide solo los que uses. |
| `rutasPermitidas` | string[] | No | Carpetas bajo las que `leerArchivo`/`escribirArchivo` pueden trabajar (ver §5). Admite variables como `%APPDATA%`. |
| `tipo` | string | No | `"html"` (por defecto): tu HTML es toda la tarjeta. `"web"`: tu HTML es solo la barra de controles (52 px) y el shell carga `url` en su propio WebView2 debajo, sin iframe (ver §3.1). `"app"`: tarjeta 100 % nativa (sin HTML ni navegador): el shell dibuja selector y barra e incrusta una aplicación instalada (ver §3.2); exige el permiso `incrustar-app`. |
| `url` | string | Solo `tipo:"web"` | Página inicial de la vista web. La URL guardada en la config de la instancia manda sobre esta. |
| `zoom` | número | `tipo:"web"` / `"app"` | Zoom inicial en % (web: 25–300; app: 50–200). El guardado en config manda. |

## 3. La API `window.Novanner`

Antes de cargar tu HTML, el host inyecta este objeto. Ya está disponible
cuando corre tu primer `<script>`:

```js
window.Novanner = {
  tema: { /* ver §4 */ },
  config: { /* tu config persistente, ver §6 */ },

  guardarConfig(obj),            // → Promise
  abrirUrl(url),                 // → Promise
  lanzarApp(ruta, args),         // → Promise<boolean>   (permiso "lanzar-app")
  procesoCorriendo(nombreExe),   // → Promise<boolean>   (permiso "lanzar-app")
  leerArchivo(ruta),             // → Promise<string>    (permiso "leer-archivo")
  escribirArchivo(ruta, texto),  // → Promise            (permiso "escribir-archivo")
  alCambiarTema(cb),             // cb(tema) al cambiar el tema del shell
  vistaWeb(obj),                 // → Promise<estado>    (solo tipo "web", §3.1)
  alCambiarVistaWeb(cb)          // cb(estado) cuando la página navega
}
```

Todas las operaciones asíncronas devuelven promesas: usa `await` o
`.then()/.catch()`. Si falta un permiso o la ruta no está permitida, la
promesa **rechaza** con un error: captura siempre el fallo y muéstralo en
la tarjeta, no lo dejes en silencio.

### Funciones

#### `guardarConfig(obj)` → `Promise`

Persiste `obj` como la config del plugin. La próxima vez que el plugin
cargue, ese objeto estará en `Novanner.config`. Guarda el objeto
**completo** (sustituye al anterior, no mezcla). Sin permiso especial.

```js
await Novanner.guardarConfig({ url: "https://ejemplo.com", zoom: 110 });
```

#### `abrirUrl(url)` → `Promise`

Abre la URL en el navegador por defecto del sistema. Sin permiso especial.
Solo acepta `http://` y `https://`.

```js
await Novanner.abrirUrl("https://tonymoronymuse.github.io/PendientesDDG/");
```

#### `lanzarApp(ruta, args)` → `Promise<boolean>` · permiso `lanzar-app`

Lanza un ejecutable. `ruta` admite variables de entorno (`%LOCALAPPDATA%`,
`%APPDATA%`, `%ProgramFiles%`…). `args` es un arreglo de argumentos.
Resuelve `true` si el proceso arrancó y `false` si la ruta no existe o no
se pudo lanzar (así puedes probar varias rutas candidatas en orden).

```js
const ok = await Novanner.lanzarApp(
  "%LOCALAPPDATA%\\AgrupacionIA Tauri PoC\\AgrupacionIA Tauri PoC.exe",
  ["--site", "gemini"]
);
if (!ok) { /* probar otra ruta o avisar en la tarjeta */ }
```

#### `procesoCorriendo(nombreExe)` → `Promise<boolean>` · permiso `lanzar-app`

Dice si hay un proceso con ese nombre de ejecutable en marcha
(p. ej. `"AgrupacionIA Tauri PoC.exe"`). Útil para decidir entre lanzar la
app o pedirle algo a la instancia que ya vive.

#### `leerArchivo(ruta)` → `Promise<string>` · permiso `leer-archivo`

Lee un archivo de texto (UTF-8) y resuelve con su contenido. La ruta debe
estar **bajo** alguna de las `rutasPermitidas` del manifest; en caso
contrario rechaza. Admite `%APPDATA%` y demás variables. Si el archivo no
existe, rechaza: captura el error y usa valores por defecto.

```js
try {
  const texto = await Novanner.leerArchivo(
    "%APPDATA%\\com.tonymorony.agrupacionia.poc\\sitios.json"
  );
  const datos = JSON.parse(texto);
} catch {
  // la app no está instalada o aún no creó el archivo
}
```

#### `escribirArchivo(ruta, contenido)` → `Promise` · permiso `escribir-archivo`

Escribe `contenido` (texto) en `ruta`, creando el archivo si no existe.
Mismas reglas de rutas que `leerArchivo`.

```js
await Novanner.escribirArchivo(
  "%APPDATA%\\com.tonymorony.agrupacionia.poc\\abrir-sitio.txt",
  "gemini"
);
```

#### `alCambiarTema(cb)`

Registra una función que el host llama con el nuevo tema cada vez que el
usuario cambia el tema del shell. Equivale a escuchar el evento
`novanner-tema` en `window`, cuyo `detail` es el tema:

```js
Novanner.alCambiarTema(aplicarTema);
// o bien:
window.addEventListener("novanner-tema", (e) => aplicarTema(e.detail));
```

### 3.1 Plugins tipo `web`: la página la carga el shell

Con `"tipo": "web"` en el manifest, el shell renderiza la página en
un WebView2 que llena la tarjeta, como **navegación principal, sin
iframe**. Así cargan muse.ai, Google y cualquier sitio que bloquee
marcos, la navegación y el login funcionan como en un navegador, y la
sesión persiste en el entorno WebView2 compartido entre reinicios.
Desde la 0.6.2 los controles son nativos del shell (sin HTML ni
renderer propio) y desde la 0.6.6 son un **botón ⚙** en la esquina
superior derecha que abre un **panel de configuración** (dirección,
recargar, zoom, abrir en navegador, fijar/ocultar el botón, aviso de
descargas). El puente `Novanner` **no** se inyecta en la página.

La vista se maneja con `vistaWeb(obj)`, que resuelve el estado
`{ url, zoom, barraVisible, barraExpandida, panelAbierto, botonTamano }` (también persistido en la config de tu instancia):

```js
await Novanner.vistaWeb({ accion: "navegar", url: "https://muse.ai/" });
await Novanner.vistaWeb({ accion: "recargar" });
await Novanner.vistaWeb({ accion: "zoom", zoom: 60 });       // zoom real de WebView2
await Novanner.vistaWeb({ accion: "barra", visible: false }); // ocultar el botón ⚙ (persistente; se revela en la esquina)
await Novanner.vistaWeb({ accion: "barraTemporal", expandida: true });  // abrir el panel sobre la página
await Novanner.vistaWeb({ accion: "botonTamano", tamano: 52 });       // tamaño del botón ⚙: 32/40/52 (0.6.7, persistente)
const estado = await Novanner.vistaWeb({ accion: "estado" });
Novanner.alCambiarVistaWeb((estado) => { /* la página navegó */ });
```

La página ocupa siempre toda la tarjeta y el botón ⚙ / panel flota
ENCIMA de ella (0.5.1): abrirlo nunca mueve la página. Fijado
(`barraVisible: true`), el botón se ve siempre; oculto, aparece al
pasar el cursor por la esquina superior derecha. Su tamaño
(Pequeño 32 / Mediano 40 / Grande 52 px, `botonTamano`) se elige en
el propio panel y se guarda por instancia. Un clic fuera del
panel, Escape o la ✕ lo cierra y el shell avisa con
`panelAbierto: false` en el estado. Desde la 0.6.8 la tarjeta web
no tiene franja nativa de agarre ni título («Página web» con punto
rojo): la página ocupa toda la tarjeta, de borde a borde, y la
tarjeta se mueve y redimensiona desde el modo edición del
escritorio (ahí el overlay deja pasar los clics y toda la tarjeta
es el agarre). Los plugins HTML y tipo `app` conservan su franja.

**Enlaces y descargas (ft.17).** En la vista web, un enlace normal
navega dentro del widget; uno en ventana nueva (`target=_blank`,
`window.open` sin tamaño, Ctrl+clic, clic medio) abre en el
navegador del sistema; un popup con tamaño (flujo de login OAuth)
queda como ventana WebView2 compartiendo el perfil, para que la
sesión vuelva al widget. Las descargas bajan a la carpeta Descargas
del usuario con su nombre (sin sobrescribir: `nombre (1).exe`) y la
botón ⚙ avisa con un punto y el panel muestra el texto al iniciar y
al terminar; el shell también dispara el evento `novanner-descarga`
(`{estado, nombre}`).
Solo se abren esquemas `http`/`https`/`mailto`; cualquier otro se
rechaza y queda en el log. El plugin *Página web*
incluido es la referencia completa de este modo.

### 3.2 Plugins tipo `app`: una aplicación instalada en la tarjeta (ft.11, nativo desde ft.15)

Con `"tipo": "app"` y el permiso **`incrustar-app`**, la tarjeta es
**100 % nativa**: sin HTML, sin WebView2 y sin menú de navegador
(Tony, ft.14: «no tiene nada que ver con un navegador, solo se debe
poder poner una aplicación ahí»). El manifest no lleva `entrada`.
El shell dibuja, con los colores y la fuente del tema:

- **Selector nativo** (sin app elegida, visible al instante):
  buscador, lista de aplicaciones instaladas del menú Inicio,
  *Elegir* y *Elegir un ejecutable…* (.exe/.lnk). Las **posibles
  incompatibles** (Store/UWP, las que piden administrador) no salen
  en la lista principal: van tras *Mostrar posibles incompatibles
  (N)*; elegir una funciona vía vista viva. Es una heurística
  («posibles»): si una app se incrusta o no se decide al existir su
  ventana.
- **Barra nativa ocultable** (46 px): nombre de la app, modo
  (Auto → Interactiva → Vista viva), *Cambiar*, *Normal*/*Volver*,
  *Cerrar* (con confirmación en dos clics) y *Ocultar*, que la
  colapsa a una franja fina arriba (la app ocupa toda la tarjeta;
  pasar el puntero por la franja revela la barra un momento y
  hacer clic la fija visible). Clic derecho en la tarjeta: menú
  nativo del shell (cambiar app, modo, mostrar la barra, abrir en
  ventana normal, cerrar la app, quitar tarjeta).

La app vive en uno de dos modos:

- **Interactiva** (principal): la ventana real de la app se incrusta
  en la tarjeta sin su marco (reparenting + recorte a la tarjeta).
  Clic y teclado van a la app. Sin zoom (ft.16: solo alejaba la
  ventana sin ajustarla): la ventana se **ajusta exactamente** al
  área de la tarjeta — completa con la barra oculta, bajo la barra
  con ella visible — y al redimensionar la tarjeta se reajusta.
- **Vista viva** (respaldo): miniatura DWM en vivo ajustada al área
  manteniendo la proporción; clic en la tarjeta trae la app real al
  frente. Respaldo **automático** cuando la app se resiste —
  Store/UWP (`ApplicationFrameWindow`), administrador, ventanas que
  se recrean, o un `SetParent` rechazado — y la barra lo indica en
  la línea de estado. La tarjeta nunca queda muerta ni en negro.

La elección se persiste por instancia (app, modo, barra; cada
tarjeta es independiente y dos tarjetas nunca se pelean por la
misma ventana). Al elegir una app ya abierta se adopta su ventana;
si no, se lanza y se espera su ventana (hasta 20 s). Estados:
`sin-app` · `abriendo` · `lista` · `normal` · `cerrada` · `error`
(app cerrada muestra *Reabrir*).

Ciclo de vida: cerrar la tarjeta o el shell **restaura** la ventana
de la app al escritorio (estilo y posición originales); nunca la
mata. Solo *Cerrar* (confirmado) la cierra. La ventana incrustada
no aparece en Alt-Tab (es hija de la tarjeta); en vista viva la app
sigue siendo ventana normal y sí aparece. El plugin *Aplicación*
incluido es la referencia completa.

Límites honestos: algunas apps (juegos con anti-cheat, ventanas con
protección de captura, ciertos Electron/Chrome con varias ventanas)
pueden negarse o comportarse raro al incrustarse; para eso está la
vista viva. Alguna app con tamaño mínimo grande se recortará al
ajustarse a una tarjeta pequeña. La
lista del selector muestra nombres sin iconos (lista nativa simple).

## 4. El tema

`Novanner.tema` describe el aspecto actual del shell para que tu tarjeta
se vea parte del escritorio y no un parche:

| Campo | Tipo | Qué es |
|---|---|---|
| `oscuro` | boolean | `true` si el tema del shell es oscuro. |
| `primario` | string `#rrggbb` | Color principal del tema. |
| `secundario` | string `#rrggbb` | Color secundario. |
| `terciario` | string `#rrggbb` | Color terciario / de apoyo. |
| `superficie` | string (color CSS) | Fondo de tarjeta recomendado; puede llevar alfa para el efecto cristal. |
| `texto` | string (color CSS) | Color de texto principal. |
| `textoSuave` | string (color CSS) | Color de texto secundario. |
| `borde` | string (color CSS) | Color de bordes y separadores. |
| `redondeo` | número | Radio de esquina de las tarjetas, en píxeles. |
| `fuente` | string | Familia tipográfica del shell (valor CSS `font-family`). |

El fondo del WebView es **transparente**: tu plugin pinta su propia tarjeta.
La receta glass recomendada es un contenedor a pantalla completa con
`background: tema.superficie`, `border: 1px solid tema.borde`,
`border-radius: tema.redondeo px` y un `backdrop-filter: blur(...)`.
Lo más práctico es volcar el tema a variables CSS al cargar y en cada
cambio:

```js
function aplicarTema(tema) {
  const r = document.documentElement.style;
  r.setProperty("--superficie", tema.superficie);
  r.setProperty("--texto", tema.texto);
  r.setProperty("--texto-suave", tema.textoSuave);
  r.setProperty("--borde", tema.borde);
  r.setProperty("--primario", tema.primario);
  r.setProperty("--redondeo", tema.redondeo + "px");
  r.setProperty("--fuente", tema.fuente);
}
aplicarTema(Novanner.tema);
Novanner.alCambiarTema(aplicarTema);
```

Colores de marca de la casa, por si quieres acentos propios además del
tema: azul eléctrico `#00BFFF` y rojo `#E61414`.

## 5. Permisos y `rutasPermitidas`

Los permisos se declaran en el manifest y el usuario los ve antes de
activar el plugin. Sin el permiso declarado, la función rechaza siempre.

| Permiso | Habilita | Notas |
|---|---|---|
| `lanzar-app` | `lanzarApp`, `procesoCorriendo` | Lanzar ejecutables arbitrarios es delicado: pide este permiso solo si tu plugin de verdad abre una app. |
| `incrustar-app` | tarjeta nativa `tipo:"app"` | Incrustar la ventana de otra app en la tarjeta y lanzarla. Sin este permiso, un plugin `tipo:"app"` se rechaza al instalar. |
| `leer-archivo` | `leerArchivo` | Solo bajo `rutasPermitidas`. |
| `escribir-archivo` | `escribirArchivo` | Solo bajo `rutasPermitidas`. |

`abrirUrl`, `guardarConfig` y el tema no necesitan permiso.

`rutasPermitidas` es la lista blanca de carpetas para leer/escribir:

```json
"permisos": ["leer-archivo", "escribir-archivo"],
"rutasPermitidas": ["%APPDATA%\\com.tonymorony.agrupacionia.poc"]
```

- Una ruta es válida si, ya expandidas las variables (`%APPDATA%`,
  `%LOCALAPPDATA%`…), queda **dentro** de alguna carpeta de la lista
  (la propia carpeta o una subcarpeta/archivo suyo).
- Las rutas con `..` que intenten salirse de la carpeta permitida se
  rechazan.
- Declara la carpeta más estrecha posible: la de datos de tu app, no
  `%APPDATA%` a secas.

## 6. Config persistente

Cada **instancia** tiene un objeto de config propio, guardado por el
host y entregado en `Novanner.config` al cargar. Cada tarjeta que
el usuario coloca es una instancia independiente (su id va en
`Novanner.instancia` y en el campo `instancia` del widget en
`shell.json`); su config vive en
`plugins\<id>\instancias\<instancia>.json`, así dos tarjetas del mismo
plugin no se pisan (p. ej. dos *Página web* con enlaces distintos). La
primera tarjeta de cada plugin es la instancia `principal` y hereda el
`config.json` de versiones anteriores a ft.4. Ojo: el perfil WebView2
de los plugins `tipo:"web"` sí es compartido por plugin (un solo
login para todas sus tarjetas). Tú decides la forma de la config:

```js
// Al cargar: mezcla tus valores por defecto con lo guardado.
const config = Object.assign({ url: "https://ejemplo.com", zoom: 100 },
                             Novanner.config);

// Cuando el usuario cambie algo: guarda el objeto completo.
config.zoom = 120;
await Novanner.guardarConfig(config);
```

Consejos: valida lo que venga de `config` (puede ser de una versión
anterior de tu plugin) y no guardes en cada tecla; un pequeño *debounce*
de 250 ms basta.

## 7. Ejemplo mínimo funcional: un reloj

Carpeta `reloj/` con dos archivos.

`manifest.json`:

```json
{
  "id": "reloj",
  "nombre": "Reloj",
  "descripcion": "La hora, con el tema del shell. Al hacer clic abre una web.",
  "version": "1.0.0",
  "autor": "Tony Morony",
  "ancho": 260,
  "alto": 140,
  "entrada": "index.html",
  "permisos": [],
  "rutasPermitidas": []
}
```

`index.html`:

```html
<!DOCTYPE html>
<html lang="es">
<head>
<meta charset="utf-8">
<title>Reloj</title>
<style>
  :root{
    --superficie:rgba(18,22,32,.78); --texto:#F4F7FB;
    --texto-suave:rgba(244,247,251,.62); --borde:rgba(255,255,255,.14);
    --primario:#00BFFF; --redondeo:18px;
    --fuente:"Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;
  }
  *{box-sizing:border-box;margin:0}
  html,body{height:100%;background:transparent}
  body{font-family:var(--fuente);color:var(--texto)}
  .tarjeta{
    height:100%;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:4px;
    background:var(--superficie);border:1px solid var(--borde);
    border-radius:var(--redondeo);backdrop-filter:blur(18px);cursor:pointer;
  }
  .hora{font-size:40px;font-weight:700;font-variant-numeric:tabular-nums}
  .hora b{color:var(--primario)}
  .fecha{font-size:12px;color:var(--texto-suave);text-transform:capitalize}
</style>
</head>
<body>
  <main class="tarjeta" id="tarjeta" title="Clic: abrir en el navegador">
    <div class="hora" id="hora">--<b>:</b>--</div>
    <div class="fecha" id="fecha">hola</div>
  </main>
<script>
  "use strict";
  const host = window.Novanner;

  function aplicarTema(tema) {
    if (!tema) return;
    const r = document.documentElement.style;
    r.setProperty("--superficie", tema.superficie);
    r.setProperty("--texto", tema.texto);
    r.setProperty("--texto-suave", tema.textoSuave);
    r.setProperty("--borde", tema.borde);
    r.setProperty("--primario", tema.primario);
    r.setProperty("--redondeo", tema.redondeo + "px");
    r.setProperty("--fuente", tema.fuente);
  }
  aplicarTema(host.tema);
  host.alCambiarTema(aplicarTema);

  function pintar() {
    const ahora = new Date();
    const hh = String(ahora.getHours()).padStart(2, "0");
    const mm = String(ahora.getMinutes()).padStart(2, "0");
    document.getElementById("hora").innerHTML = hh + "<b>:</b>" + mm;
    document.getElementById("fecha").textContent =
      ahora.toLocaleDateString("es-MX", { weekday: "long", day: "numeric", month: "long" });
  }
  pintar();
  setInterval(pintar, 10000);

  document.getElementById("tarjeta").addEventListener("click", () => {
    host.abrirUrl("https://tonymoronymuse.github.io/PendientesDDG/");
  });
</script>
</body>
</html>
```

Eso es todo: tema aplicado, reloj vivo y un clic que usa la API. A partir
de ahí, añade permisos solo cuando los necesites.

## 8. Instalar un plugin

### Desde Configuración (recomendado, ft.5)

En **Configuración → Plugins ft → Agregar plugin…** elige un paquete
`.zip` o, con *Desde una carpeta…*, la carpeta del plugin. No hace falta
actualizar todo el programa para agregar o actualizar un solo plugin.

Formato del paquete `.zip`:

```text
mi-plugin-1.0.0.zip
├── manifest.json     ← en la raíz del zip…
└── index.html
```

o con una única carpeta raíz:

```text
mi-plugin-1.0.0.zip
└── mi-plugin/
    ├── manifest.json
    └── index.html
```

- Antes de instalar, Configuración valida el manifest (`id` en
  minúsculas con guiones, `nombre`, `entrada` existente, `tipo`
  `html`/`web`, permisos conocidos) y te muestra el plugin y **los
  permisos que pide**; tú confirmas.
- Las rutas que escapan de la carpeta del plugin (zip-slip) se rechazan.
- Si ya hay un plugin con ese `id`, instalarlo lo **actualiza**
  conservando su `config.json` y sus `instancias/` (la configuración de
  cada tarjeta). El plugin instalado queda marcado como no incluido, así
  la sincronización de plugins incluidos nunca lo sobrescribe.
- Carga en caliente: aparece en la lista y en el editor del escritorio
  sin reiniciar el shell.
- Con **Exportar** (junto a cada plugin en la lista) generas el `.zip`
  de un plugin instalado, sin su configuración, listo para compartir o
  respaldar y reinstalar con *Agregar plugin…*.

### A mano

1. Copia la carpeta del plugin (con su `manifest.json` e `index.html`) a:

   ```
   %APPDATA%\Novanner\plugins\<id>\
   ```

   Puedes pegar `%APPDATA%\Novanner\plugins` en la barra de
   direcciones del Explorador de Windows para llegar directo.

2. Abre **Configuración** de Norbanner ft TonyMorony: el plugin aparece en
   la lista de widgets, con su nombre, descripción y permisos.
3. Actívalo y colócalo en el escritorio como cualquier otro widget.

Para actualizar un plugin, sustituye los archivos de su carpeta y
desactívalo/vuélvelo a activar (o reinicia el shell) para que recargue.
Para desinstalarlo, desactívalo en Configuración → Plugins ft y borra su carpeta; su config persistente
se descarta con él.

> Los plugins incluidos en el repositorio (`plugins/agrupacionia/` y
> `plugins/pagina-web/`) se copian a esa misma carpeta al instalar el
> fork, y sirven como referencia viva de esta API.

## 9. Limitaciones y buenas prácticas

- **Iframes y `X-Frame-Options`.** Si tu plugin incrusta una página con
  `<iframe>`, los sitios que envían `X-Frame-Options: DENY/SAMEORIGIN` o
  CSP `frame-ancestors` restrictivo —bancos, Google, Facebook, muse.ai…—
  se verán en blanco. Para mostrar una página de verdad usa
  `"tipo": "web"` (§3.1): el shell la carga como navegación principal,
  sin marco que bloquear. El iframe solo sirve para páginas propias
  (GitHub Pages, Firebase Hosting, tableros internos).
- **RAM por WebView.** Cada plugin activo es un WebView2 con su propio
  proceso: cuenta con decenas de MB por tarjeta. No abuses de timers
  rápidos ni de animaciones constantes; refresca cuando haga falta
  (p. ej. cada 30 s) y pausa lo que no se vea.
- **Tamaño fijo de diseño.** Diseña para el `ancho`×`alto` del manifest y
  haz que el contenido se adapte con rejillas flexibles (`auto-fill`,
  `minmax`) y desplazamiento interno si sobra contenido: la tarjeta no
  debe desbordar.
- **Fondo transparente.** El host no pinta fondo: si tu HTML no pinta su
  tarjeta, se verá el escritorio a través. Pinta siempre tu superficie
  glass con el tema (§4).
- **Errores visibles.** Si una promesa rechaza (permiso, archivo ausente,
  app no encontrada), dilo en la propia tarjeta con un mensaje claro.
  Un plugin mudo parece roto; uno que explica qué falta se arregla solo.
- **Sin red por defecto.** Salvo que tu plugin sea «de internet», no
  cargues recursos externos: funcionará más rápido, sin conexión y sin
  sorpresas.
- **Permisos mínimos.** Declara solo los permisos y rutas que uses. Es lo
  que el usuario revisa antes de activar tu plugin, y lo que limita el
  daño si algo sale mal.
