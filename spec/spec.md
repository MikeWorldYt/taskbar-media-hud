# Especificación — win-reprod

| | |
|---|---|
| Versión del documento | 0.1 |
| Fecha | 2026-11-30 |
| Estado | Borrador; v0.1 compila y arranca |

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
| RF-01 | Mostrar título, artista y carátula de la sesión activa. | v0.1 |
| RF-02 | Botones anterior, reproducir/pausar y siguiente. | v0.1 |
| RF-03 | El icono de reproducir/pausar refleja el estado real. | v0.1 |
| RF-04 | Si hay varias apps con sesión, mostrar cuántas y permitir pasar de una a otra con un clic en la carátula. | v0.1 |
| RF-05 | Si la app elegida se cierra, volver a la sesión que elija Windows. | v0.1 |
| RF-06 | Mostrar un estado vacío ("Nada sonando") cuando no hay sesiones. | v0.1 |
| RF-07 | Ventana arrastrable. | v0.1 |
| RF-08 | Icono en la bandeja con Mostrar/ocultar y Salir. | v0.1 |
| RF-09 | Recordar la posición del widget entre ejecuciones. | v0.2 |
| RF-10 | Arrancar con Windows (opcional, desde la bandeja). | v0.2 |
| RF-11 | Barra de progreso y salto a posición (seek). | v0.3 |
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
| RNF-05 | No roba el foco al aparecer ni al pulsar botones. |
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
```

- `media-core` tiene un único hilo dueño del `SessionManager`. Recibe órdenes por un canal y,
  cada 500 ms, lee el estado; si cambió, llama al callback.
- `apps/desktop` convierte el callback en el evento `media-state` y los comandos de la UI en
  órdenes al `MediaHandle`.
- La carátula solo se vuelve a leer cuando cambia la canción.

### Decisiones

| Decisión | Motivo |
|---|---|
| Rust en vez de Python | Un `.exe` pequeño, menos RAM para algo que está siempre abierto, sin problemas de empaquetado. |
| Tauri en vez de Win32 puro | Ventana transparente, siempre encima, bandeja y UI flexible con poco código. |
| Ventana flotante en vez de deskband | Las deskbands no existen en Windows 11. |
| Polling (v0.1) en vez de eventos | Más simple y robusto para empezar; se cambia en v0.2. |
| `media-core` separado | Se puede probar y reutilizar sin Tauri (CLI, otro frontend). |

## 6. Contrato UI ↔ backend

### Comandos (`invoke`)

| Comando | Argumentos | Efecto |
|---|---|---|
| `toggle_play_pause` | — | Reproduce o pausa la sesión activa. |
| `next_track` | — | Siguiente pista. |
| `previous_track` | — | Pista anterior. |
| `cycle_source` | — | Fija la siguiente app con sesión como activa. |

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
}
```

## 7. Roadmap

| Versión | Contenido |
|---|---|
| v0.1 | RF-01…RF-08. Primera compilación y prueba con Spotify + YouTube Music. |
| v0.2 | Eventos nativos de GSMTC en vez de polling. RF-09, RF-10. Una sola instancia. |
| v0.3 | RF-11, RF-12, RF-13. |
| v0.4 | RF-14, ventana de ajustes, persistencia de configuración. |
| v1.0 | Instalador firmado, actualizaciones automáticas. |

## 8. Preguntas abiertas

- ¿Volumen por app? Requeriría la API de audio de Windows (`IAudioSessionManager2`), aparte de GSMTC.
- ¿Posición por defecto encima de la taskbar o encima de ella solapándola (modo compacto)?
- ¿Qué hacer con Firefox, que publica un AppUserModelId poco legible?
- ¿Mostrar el widget solo cuando hay algo sonando?

## 9. Verificación manual (v0.1)

1. Abrir Spotify y reproducir: el widget muestra canción, artista y carátula.
2. Pulsar pausa, siguiente y anterior: Spotify responde.
3. Abrir YouTube Music en Chrome y reproducir: el badge muestra 2; clic en la carátula cambia a Chrome.
4. Cerrar Chrome: el widget vuelve a Spotify.
5. Cerrar todas las apps: aparece "Nada sonando" y los botones se atenúan.
6. Mover el widget, ocultarlo y mostrarlo desde la bandeja; salir desde la bandeja.
