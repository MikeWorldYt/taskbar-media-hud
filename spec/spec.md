# Especificación — taskbar-media-hud (Taskbar Media HUD)

| | |
|---|---|
| Versión del documento | 0.3 |
| Fecha | 2026-11-30 |
| Estado | Borrador; app 0.0.3: panel oculto en un borde (arriba, izquierda o derecha), letras y ventana de ajustes |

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
- Búsqueda, playlists, biblioteca.
- "Me gusta" / valoraciones: GSMTC no expone ni el estado ni la acción (ver RF-18: el título lleva a la app).
- Control de volumen por app (GSMTC no lo ofrece; sería otra API, ver §8).
- macOS / Linux.
- Insertarse dentro de la taskbar (deskband): no existe en Windows 11.

## 3. Requisitos funcionales

| ID | Requisito | Versión |
|---|---|---|
| RF-01 | Mostrar título, artista y carátula de la sesión activa. La carátula es un disco redondo (sin agujero) que gira mientras suena y se detiene en pausa. | v0.1 |
| RF-02 | Botones aleatorio, anterior, reproducir/pausar, siguiente y repetir. Aleatorio y repetir se ven en verde con un punto si están activos (repetir pista añade un "1"; el ciclo es no → lista → pista) y atenuados si la app no deja cambiarlos. Los navegadores no los pasan a GSMTC: con YouTube Music como pestaña visible de su ventana se leen y pulsan los botones de la página (UI Automation); ahí aleatorio mezcla la cola y no tiene estado. | v0.1 |
| RF-03 | El icono de reproducir/pausar refleja el estado real. | v0.1 |
| RF-04 | Si hay varias apps con sesión, mostrar cuántas y permitir pasar de una a otra con un clic en el nombre de la app. | v0.1 |
| RF-05 | Si la app elegida se cierra, volver a la sesión que elija Windows. | v0.1 |
| RF-06 | Mostrar un estado vacío ("Nothing playing") cuando no hay sesiones. | v0.1 |
| RF-07 | El panel vive escondido fuera de la pantalla y sale desde el borde elegido (RF-09; por defecto arriba, centrado) cuando el cursor se queda ahí 150 ms sin botón pulsado; sube 450 ms después de que el cursor salga del panel. | v0.1 |
| RF-08 | Icono en la bandeja ("Taskbar Media HUD") con "Settings…", "Keep panel open" y "Quit". "Keep panel open" es el ajuste `keepOpen`: también está en Settings → Appearance, se guarda y ambos sitios van sincronizados. | v0.1 |
| RF-09 | Borde del panel en Settings → Appearance → Location: arriba (centrado, horizontal, 500×186) o izquierda / derecha (centrado en vertical, layout vertical de 262×470: disco arriba, info centrada debajo y el gato abajo en el centro). La franja activadora es ese borde, a lo largo del panel. Al cambiarlo, el panel se cierra y la ventana se redimensiona al momento. Elegir monitor queda para v0.2. | v0.1 |
| RF-10 | Arrancar con Windows, activado por defecto; se quita en Settings → Appearance → Startup. Se guarda en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` al arrancar y al cambiar el ajuste (no en compilaciones de depuración). | v0.1 |
| RF-11 | Línea de reproducción con tiempo transcurrido y total: ondulada y animada mientras suena, recta en pausa. Clic en la línea salta a esa posición si la app lo permite. Se oculta si la duración es desconocida. | v0.1 |
| RF-15 | Letra de la canción: con la rueda hacia abajo sobre el panel, la info (fuente, título, artista, línea y botones) sale por arriba y entra la letra desde abajo; rueda arriba vuelve. El disco y el gato no se mueven. Letra sincronizada: resalta y centra la línea que suena. Sin tiempos: se desplaza con la rueda y al llegar arriba vuelve a la info. Sin letra: "No lyrics". Se busca en LRCLIB solo al mostrarla y se cachea por pista. | v0.1 |
| RF-16 | El Bongo Cat asoma en la esquina inferior derecha. Solo mueve las patas, como alguien que toca al ritmo: sigue el pulso (no cada nota ni los redobles), baja las dos en el 1 del compás y en los bombos y una, alternando, en el resto, y las sube enseguida (35 % del pulso, 70–170 ms). En cada golpe el cuerpo se aplasta rápido (algo más con las dos patas) y al subir las patas vuelve con un pequeño rebote, como un cabeceo. Si un pulso se retrasa más de un 15 % del periodo, golpea igual y sigue así hasta 2 pulsos; luego descansa con las patas arriba, igual que en pausa (además algo apagado). El tempo se busca siempre entre 60 y 200 BPM con preferencia suave por ~120 (no se ajusta a mano); entre un tempo y su doble o mitad decide la batería sin platillos (graves y medios-bajos), así no se engancha a los hi-hats. El detector corrige fase y tempo poco a poco (30 % del desfase y 10 % del tempo por estimación; un salto de fase necesita 3 estimaciones seguidas), no pasa al doble o a la mitad del tempo salvo que la otra opción gane 3 s seguidos (una vez asentado) y, si los golpes graves dejan de caer en el pulso (cambio brusco de tempo), olvida la historia vieja y se reengancha en ~1–2 s. Si deja de oír golpes 1,5 s (un corte de batería) deja de tocar, pero recuerda el tempo 45 s: cuando vuelve la batería, si el segundo golpe cae a 1 o 2 periodos del primero, retoma en ese mismo golpe con el tempo recordado. La escucha está encendida mientras suena música aunque el panel esté cerrado, así al abrirlo ya lleva el ritmo. Fotogramas en `ui/characters/bongo-cat/{up,left,right,down}.png`; el personaje sale del registro `ui/js/characters.js` y cambia al momento si se elige otro en los ajustes. | v0.1 |
| RF-17 | Ventana de ajustes ("Settings…" en la bandeja): ventana normal con marco, ~380×500, con pestañas Rhythm (BPM en vivo y afinado) y Appearance (Location y personaje), no siempre encima; cerrarla solo la oculta. Muestra el BPM en vivo y un punto que destella en cada golpe; sliders de desfase (−200…200 ms, positivo = golpea antes), sensibilidad (confianza mínima 0,05…0,6); el rango de tempo no se ajusta (ver RF-16); selector de personaje (de momento solo Bongo Cat) y "Reset". Los cambios se aplican al momento y se guardan en `settings.json` (carpeta de configuración de la app). Al arrancar se cargan; si el archivo falta o no es válido se usan los de fábrica. | v0.1 |
| RF-18 | Clic en el título: trae al frente la app donde suena y, en navegadores (Chromium y Firefox), selecciona la pestaña de esa canción, para poder darle "me gusta" allí. Sin subrayado; solo se ilumina al pasar el ratón. | v0.1 |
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

┌──────────── crates/lyrics ──────────────────────────┐
│  LRCLIB (HTTP, ureq) → letra sincronizada o texto   │
└─────────────────────────────────────────────────────┘

┌──────────── crates/app-focus ───────────────────────┐
│  Win32 + UI Automation: enfoca la app / pestaña     │
└─────────────────────────────────────────────────────┘

┌──────────── crates/audio-beat ──────────────────────┐
│  captura loopback WASAPI (cpal) → Detector → "beat" │
│  activa con el panel abierto o los ajustes visibles │
└─────────────────────────────────────────────────────┘
```

- `media-core` tiene un único hilo dueño del `SessionManager`. Recibe órdenes por un canal y,
  cada 500 ms, lee el estado; si cambió, llama al callback.
- `apps/desktop` convierte el callback en el evento `media-state` y los comandos de la UI en
  órdenes al `MediaHandle`.
- La carátula se lee al cambiar de canción y se relee a 1, 3 y 8 s (los navegadores la publican
  tarde); si sigue sin haber, se reintenta cada 2 s.
- `apps/desktop/src/reveal.rs` tiene un segundo hilo que mira el cursor cada 30 ms (Win32
  `GetCursorPos`). Al abrir, coloca la ventana arriba y emite `panel: true`; la UI anima la
  bajada con CSS. Al cerrar, emite `panel: false` y, cuando termina la animación (260 ms), saca
  la ventana de la pantalla.
- Al arrancar, la ventana se deja 600 ms en su sitio (invisible) antes de sacarla: si nace fuera
  de la pantalla, WebView2 no la pinta.
- `audio-beat` captura lo que suena por la salida por defecto (loopback, sin micrófono), lo pasa a
  mono, filtra graves (~150 Hz) y mide la energía en bloques de 20 ms. Hay golpe si la energía
  sube, supera 1,5 × la media del último segundo y han pasado ≥ 120 ms desde el anterior. Se
  reabre solo si falla o cambia la salida (auriculares). `src/beat.rs` (`BeatGate`) la enciende
  si el panel está abierto (aviso de `reveal.rs`) o la ventana de ajustes está visible, y la apaga
  cuando no se da ninguna de las dos. El afinado (`Tuning`) se cambia en caliente con
  `BeatHandle::set_tuning`.
- `src/settings.rs` guarda los ajustes (`Settings`) en `app_config_dir()/settings.json`.
  `src/window.rs` crea la ventana `settings` (`ui/settings.html`) la primera vez que se abre y,
  al cerrarla, solo la oculta.
- `lyrics` consulta LRCLIB (`/api/get` con título, artista, álbum y duración; si falla,
  `/api/search`, también partiendo "Artista - Título" para vídeos de YouTube). Limpia
  "(Official Video)", "VEVO", " - Topic"… El comando `get_lyrics` lo llama en `spawn_blocking`.
- `app-focus` busca, en orden: una ventana cuyo título contenga el de la pista (Spotify, pestaña
  activa); una pestaña (`TabItem` de UI Automation, sin entrar en el contenido de las páginas) en
  ventanas `Chrome_WidgetWin_1` / `MozillaWindowClass`, primero las del ejecutable de la fuente;
  y por último cualquier ventana de ese ejecutable. Restaura si está minimizada y la pone delante.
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
| `toggle_shuffle` | — | Activa o desactiva el aleatorio de la sesión activa. |
| `cycle_repeat` | — | Repetir: no → lista → pista → no. |
| `page_controls` | — | Lee aleatorio/repetir de YouTube Music en el navegador: `{ shuffle: boolean, repeat: "none" \| "track" \| "list" \| null }`. |
| `press_page_control` | `{ control: "shuffle" \| "repeat" }` | Pulsa ese botón de YouTube Music. Devuelve `false` si no lo encontró. |
| `seek` | `{ positionMs: number }` | Salta a esa posición (ms desde el inicio de la pista). |
| `focus_source` | `{ source: string \| null, title: string }` | Trae al frente la app (y la pestaña) donde suena. Devuelve `false` si no la encontró. |
| `get_lyrics` | `{ query: { title, artist, album, durationMs } }` | Busca la letra en LRCLIB. Devuelve `Lyrics` o `null` si no hay; error si falla la red. |
| `get_settings` | — | Devuelve los ajustes actuales (`Settings`). |
| `set_settings` | `{ settings: Settings }` | Sanea, aplica al detector, emite `settings-changed` y guarda en disco. Los campos que faltan toman su valor por defecto: `{ settings: {} }` restablece todo. |

Los comandos de medios devuelven `Result<(), String>`; el error solo ocurre si el hilo de medios
murió. `set_settings` devuelve error si no pudo guardar el archivo (los ajustes ya se aplicaron).

`Settings` (camelCase):

```ts
{
  tuning: {
    offsetMs: number;       // desfase; positivo = el gato golpea antes (defecto 40)
    minConfidence: number;  // confianza mínima para emitir golpes (defecto 0.2)
  };
  character: string;        // clave de ui/js/characters.js (defecto "bongo-cat")
  position: "top" | "left" | "right";  // borde del panel (defecto "top")
  launchAtStartup: boolean; // arrancar con Windows (defecto true)
  keepOpen: boolean;        // panel siempre abierto, = "Keep panel open" de la bandeja (defecto false)
}
```

`Lyrics` (camelCase):

```ts
{
  synced: { timeMs: number; text: string }[] | null;  // ordenadas por tiempo
  plain: string | null;
  instrumental: boolean;
}
```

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
  shuffle: boolean | null;            // null = la app no permite cambiarlo
  repeat: "none" | "track" | "list" | null;  // null = la app no permite cambiarlo
}
```

Los navegadores solo actualizan la posición al pausar o saltar, así que mientras `playing` la UI
calcula `positionMs + (Date.now() - updatedAtMs)`, limitado a `durationMs`.

`panel` — payload `boolean`. `true`: la UI añade la clase `open` (el panel baja). `false`: la
quita (sube). La duración de la animación CSS (`--slide`) debe coincidir con `ANIM` en `reveal.rs`.

`beat` — payload `{ confidence: number; bpm: number; kick: boolean; barBeat: number }` (confianza 0–1; tempo estimado; si el pulso es de bombo, comparando los graves de los pulsos pares e impares pasados, así un bajo constante no cuenta; y tiempo del compás de 4, 0 = el 1, el tiempo con más graves de media, aproximado). Solo
llega mientras suena música (aunque el panel esté cerrado), con el panel abierto o con la ventana de ajustes visible.

`settings-changed` — payload `Settings` (ya saneados). Se emite a todas las ventanas tras cada
`set_settings`: el panel cambia de personaje y la ventana de ajustes refresca los sliders.

## 7. Roadmap

| Versión | Contenido |
|---|---|
| v0.1 | RF-01…RF-08. Primera compilación y prueba con Spotify + YouTube Music. |
| v0.2 | Eventos nativos de GSMTC en vez de polling. Elegir monitor (RF-09). Una sola instancia. No abrir con apps a pantalla completa. |
| v0.3 | RF-12, RF-13. |
| v0.4 | RF-14 (la ventana de ajustes y la persistencia ya existen, ver RF-17). |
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
6. Cerrar todas las apps: aparece "Nothing playing" y los botones se atenúan.
7. "Keep panel open" en la bandeja lo deja abajo; desmarcarlo lo esconde. "Quit" desde la bandeja.
8. Con música sonando, el Bongo Cat cambia de pata al ritmo; en pausa se queda quieto.
   `cargo run -p audio-beat --example listen` imprime los golpes en la terminal.
9. Bandeja → "Settings…": se abre la ventana; con música, el punto destella y se ve el BPM. Mover
   el desfase o la sensibilidad cambia el gato al momento. Cerrar y volver a abrir la app: los
   ajustes siguen. "Reset" vuelve a los de fábrica. Cerrar la ventana solo la oculta.
