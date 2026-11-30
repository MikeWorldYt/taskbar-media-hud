# Especificación — win-reprod

| | |
|---|---|
| Versión del documento | 0.2 |
| Fecha | 2026-11-30 |
| Estado | Borrador; v0.1 funcionando con panel oculto en el borde superior |

## 1. Objetivo

Controlar la música que suena en el PC (venga de donde venga) desde un widget pequeño, siempre
visible junto a la taskbar, sin cambiar de ventana ni de pestaña.

## 2. Alcance

### Dentro

- Cualquier app que publique una sesión en GSMTC: Spotify, Chrome/Edge/Brave/Opera/Firefox
  (YouTube Music, YouTube, SoundCloud, etc. vía Media Session), Media Player, VLC.
- Windows 10 1809+ y Windows 11.

### Fuera

- Integraciones directas con APIs de servicios (Spotify Web API, YouTube API). GSMTC basta.
- Búsqueda, playlists, biblioteca, letras.
- Control de volumen por app (GSMTC no lo ofrece; sería otra API, ver §8).
- macOS / Linux.
- Insertarse dentro de la taskbar (deskband): no existe en Windows 11.

## 3. Requisitos funcionales

| ID | Requisito | Versión |
|---|---|---|
| RF-01 | Mostrar título, artista y carátula de la sesión activa. La carátula es un disco redondo (sin agujero) que gira mientras suena y se detiene en pausa. | v0.1 |
| RF-02 | Botones anterior, reproducir/pausar y siguiente. | v0.1 |
| RF-03 | El icono de reproducir/pausar refleja el estado real. | v0.1 |
| RF-04 | Si hay varias apps con sesión, mostrar cuántas y permitir pasar de una a otra con un clic en el nombre de la app. | v0.1 |
| RF-05 | Si la app elegida se cierra, volver a la sesión que elija Windows. | v0.1 |
| RF-06 | Mostrar un estado vacío ("Nada sonando") cuando no hay sesiones. | v0.1 |
| RF-07 | El panel vive escondido fuera de la pantalla y baja desde el borde superior (centro) cuando el cursor se queda ahí 150 ms sin botón pulsado; sube 450 ms después de que el cursor salga del panel. | v0.1 |
| RF-08 | Icono en la bandeja con "Fijar panel abierto" y Salir. | v0.1 |
| RF-09 | Configurar la zona activadora (centro, izquierda, derecha, ancho completo) y el monitor. | v0.2 |
| RF-10 | Arrancar con Windows (opcional, desde la bandeja). | v0.2 |
| RF-11 | Línea de reproducción con tiempo transcurrido y total: ondulada y animada mientras suena, recta en pausa. Clic en la línea salta a esa posición si la app lo permite. Se oculta si la duración es desconocida. | v0.1 |
| RF-15 | Letras de canciones: descartado (no aporta para este uso). | — |
| RF-16 | El Bongo Cat asoma en la esquina inferior derecha y cambia de pata en cada golpe del audio del sistema. En pausa se queda quieto y algo apagado. Fotogramas en `ui/img/bongo-*.png`. | v0.1 |
| RF-12 | Atajos de teclado globales configurables. | v0.3 |
| RF-13 | Modo compacto (solo botones). | v0.3 |
| RF-14 | Ajustes: tema, opacidad, tamaño. | v0.4 |

## 4. Requisitos no funcionales

| ID | Requisito |
|---|---|
| RNF-01 | RAM en reposo < 60 MB (objetivo), CPU en reposo ≈ 0 %. |
| RNF-02 | Respuesta a un clic < 150 ms hasta que la app de música reacciona. |
| RNF-03 | El widget nunca se cierra por un error de una app de música. |
| RNF-04 | Un solo instalador (`.exe` NSIS), sin dependencias extra salvo WebView2. |
| RNF-05 | No roba el foco al aparecer ni al pulsar botones (ventana `WS_EX_NOACTIVATE`, nunca se muestra/oculta: solo se mueve). |
| RNF-07 | Escondido no tapa clics: la ventana queda fuera de la pantalla, no solo transparente. |
| RNF-08 | No se abre por accidente al ir a las pestañas del navegador ni al arrastrar ventanas (retardo + botón sin pulsar). |
| RNF-06 | Correcto con escalado de pantalla (DPI) distinto de 100 % y con varios monitores. |

## 5. Arquitectura

```
┌──────────────── apps/desktop (Tauri) ───────────────┐
│  ui/ (WebView2)                                     │
│    js/api.js ──invoke──▶ src/commands.rs ──┐        │
│    js/api.js ◀──evento── "media-state" ◀─┐ │        │
│  src/window.rs, src/tray.rs              │ │        │
└──────────────────────────────────────────┼─┼────────┘
                                           │ │ MediaHandle (canal mpsc)
┌──────────── crates/media-core ───────────┼─▼────────┐
│  hilo "media-worker"                     │          │
│    SessionManager (GSMTC) ── callback ───┘          │
└─────────────────────────────────────────────────────┘

┌──────────── crates/audio-beat ──────────────────────┐
│  captura loopback WASAPI (cpal) → Detector → "beat" │
│  activa solo mientras el panel está abierto         │
└─────────────────────────────────────────────────────┘
```

- `media-core` tiene un único hilo dueño del `SessionManager`. Recibe órdenes por un canal y,
  cada 500 ms, lee el estado; si cambió, llama al callback.
- `apps/desktop` convierte el callback en el evento `media-state` y los comandos de la UI en
  órdenes al `MediaHandle`.
- La carátula solo se vuelve a leer cuando cambia la canción.
- `apps/desktop/src/reveal.rs` tiene un segundo hilo que mira el cursor cada 30 ms (Win32
  `GetCursorPos`). Al abrir, coloca la ventana arriba y emite `panel: true`; la UI anima la
  bajada con CSS. Al cerrar, emite `panel: false` y, cuando termina la animación (260 ms), saca
  la ventana de la pantalla.
- Al arrancar, la ventana se deja 600 ms en su sitio (invisible) antes de sacarla: si nace fuera
  de la pantalla, WebView2 no la pinta.
- `audio-beat` captura lo que suena por la salida por defecto (loopback, sin micrófono), lo pasa a
  mono, filtra graves (~150 Hz) y mide la energía en bloques de 20 ms. Hay golpe si la energía
  sube, supera 1,5 × la media del último segundo y han pasado ≥ 120 ms desde el anterior. Se
  reabre solo si falla o cambia la salida (auriculares). `reveal.rs` la enciende al abrir el panel
  y la apaga al cerrarlo.
- El gato reacciona a todo el audio del sistema, no solo a la sesión activa; la UI ignora los
  golpes si la sesión no está sonando.

### Decisiones

| Decisión | Motivo |
|---|---|
| Rust en vez de Python | Un `.exe` pequeño, menos RAM para algo que está siempre abierto, sin problemas de empaquetado. |
| Tauri en vez de Win32 puro | Ventana transparente, siempre encima, bandeja y UI flexible con poco código. |
| Ventana flotante en vez de deskband | Las deskbands no existen en Windows 11. |
| Panel oculto en el borde superior | No estorba; inspirado en los paneles de caelestia (Hyprland). |
| Mover la ventana en vez de mostrar/ocultar | `show()` activa la ventana y roba el foco. |
| Polling (v0.1) en vez de eventos | Más simple y robusto para empezar; se cambia en v0.2. |
| `media-core` separado | Se puede probar y reutilizar sin Tauri (CLI, otro frontend). |
| Ritmo por energía en graves | GSMTC no da BPM ni audio. Un detector simple basta para un gato y no necesita FFT. |
| `cpal` para la captura | Hace la captura loopback de WASAPI con poco código. |

## 6. Contrato UI ↔ backend

### Comandos (`invoke`)

| Comando | Argumentos | Efecto |
|---|---|---|
| `toggle_play_pause` | — | Reproduce o pausa la sesión activa. |
| `next_track` | — | Siguiente pista. |
| `previous_track` | — | Pista anterior. |
| `cycle_source` | — | Fija la siguiente app con sesión como activa. |
| `seek` | `{ positionMs: number }` | Salta a esa posición (ms desde el inicio de la pista). |

Todos devuelven `Result<(), String>`; el error solo ocurre si el hilo de medios murió.

### Eventos

`media-state` — se emite al arrancar y cada vez que cambia algo.

```ts
{
  source: string | null;     // AppUserModelId, p. ej. "Spotify.exe"
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  thumbnail: string | null;  // data URL
  sessionCount: number;
  positionMs: number;    // posición en el instante updatedAtMs
  durationMs: number;    // 0 = desconocida
  updatedAtMs: number;   // ms Unix
  canSeek: boolean;
}
```

Los navegadores solo actualizan la posición al pausar o saltar, así que mientras `playing` la UI
calcula `positionMs + (Date.now() - updatedAtMs)`, limitado a `durationMs`.

`panel` — payload `boolean`. `true`: la UI añade la clase `open` (el panel baja). `false`: la
quita (sube). La duración de la animación CSS (`--slide`) debe coincidir con `ANIM` en `reveal.rs`.

`beat` — payload `number` (0–1, fuerza del golpe). Solo llega con el panel abierto.

## 7. Roadmap

| Versión | Contenido |
|---|---|
| v0.1 | RF-01…RF-08. Primera compilación y prueba con Spotify + YouTube Music. |
| v0.2 | Eventos nativos de GSMTC en vez de polling. RF-09, RF-10. Una sola instancia. No abrir con apps a pantalla completa. |
| v0.3 | RF-12, RF-13. |
| v0.4 | RF-14, ventana de ajustes, persistencia de configuración. |
| v1.0 | Instalador firmado, actualizaciones automáticas. |

## 8. Preguntas abiertas

- ¿Volumen por app? Requeriría la API de audio de Windows (`IAudioSessionManager2`), aparte de GSMTC.
- ¿La zona activadora debe ser todo el borde superior o solo el centro? (Ahora: el ancho del panel, centrado.)
- ¿Qué hacer con varios monitores? (Ahora: solo el principal.)
- ¿Qué hacer con Firefox, que publica un AppUserModelId poco legible?
- ¿Mostrar el widget solo cuando hay algo sonando?

## 9. Verificación manual (v0.1)

1. Con el panel escondido, llevar el ratón al borde superior, en el centro: baja el panel.
   Apartar el ratón: sube. Ir a las pestañas del navegador rápido no debe abrirlo.
2. Abrir Spotify y reproducir: el panel muestra canción, artista y carátula.
3. Pulsar pausa, siguiente y anterior: Spotify responde. El disco gira solo mientras suena; la línea se ondula al sonar y queda recta en pausa. Clic en la línea salta a esa posición.
4. Abrir YouTube Music en Chrome y reproducir: el badge muestra 2; clic en el nombre de la app cambia a Chrome.
5. Cerrar Chrome: el panel vuelve a Spotify.
6. Cerrar todas las apps: aparece "Nada sonando" y los botones se atenúan.
7. "Fijar panel abierto" en la bandeja lo deja abajo; desmarcarlo lo esconde. Salir desde la bandeja.
8. Con música sonando, el Bongo Cat cambia de pata al ritmo; en pausa se queda quieto.
   `cargo run -p audio-beat --example listen` imprime los golpes en la terminal.
