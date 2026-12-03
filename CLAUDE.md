# CLAUDE.md

Guía para Claude Code en este repositorio.

## Qué es

`taskbar-media-hud` (Taskbar Media HUD): un panel oculto en el borde superior de la pantalla que controla la reproducción
de cualquier app (Spotify, navegadores, etc.) mediante GSMTC. La especificación, los
requisitos y el roadmap están en `spec/spec.md`: **léela antes de añadir funcionalidad** y
mantenla al día cuando cambie el comportamiento.

## Estructura y límites

- `crates/media-core/`: toda la lógica de Windows (GSMTC). **No debe depender de Tauri ni de
  ninguna UI.** Expone `spawn(callback) -> MediaHandle`, `Command` y `MediaState`.
- `crates/audio-beat/`: captura loopback y detector de golpes. Tampoco depende de Tauri. El
  detector tiene tests (`cargo test -p audio-beat`); `--example listen` lo prueba con audio real.
- `crates/lyrics/`: busca letras en LRCLIB (bloqueante, `ureq`). Sin Tauri. `--example fetch`
  la prueba con una canción real.
- `crates/app-focus/`: trae al frente la app o la pestaña del navegador que suena (Win32 + UI
  Automation). Sin Tauri; bloqueante, llamar desde `spawn_blocking`.
- `apps/desktop/`: la app Tauri. Une `media-core` con la ventana, la bandeja y la UI. `src/reveal.rs` controla el panel oculto (Win32: cursor y estilo no activable).
  `src/settings.rs` guarda los ajustes en `settings.json`; `src/beat.rs` enciende la escucha mientras suena música, si el
  panel está abierto o la ventana de ajustes (`settings`, creada en `src/window.rs`) está visible.
  Nada de llamadas a la API `windows::Media` aquí.
- `apps/desktop/ui/`: `index.html` (panel) y `settings.html` (ajustes). Los personajes viven en
  `ui/characters/<clave>/` y se registran en `ui/js/characters.js`. HTML/CSS/JS con módulos ES, sin bundler (npm solo trae la CLI de Tauri). Toda llamada al backend
  pasa por `ui/js/api.js`.
- Una app nueva (CLI, servicio de atajos…) va en `apps/<nombre>` y reutiliza `media-core`.

## Contrato UI ↔ backend

Si cambias un comando o evento, actualiza **los cuatro sitios a la vez**:
`apps/desktop/src/commands.rs` (o `events.rs`), el `generate_handler!` de `main.rs`,
`ui/js/api.js` y la sección "Contrato" de `spec/spec.md`. `MediaState` se serializa en
camelCase; su forma en JS está documentada en `ui/js/types.js`.

## Comandos

Desde la raíz:

- `cargo check --workspace`
- `cargo clippy --workspace -- -D warnings`
- `cargo fmt --all`
- `cargo test --workspace`

App Tauri (desde la raíz). Node no está en el PATH: se llama siempre con fnm.

- `fnm exec --using=24 -- npm.cmd install` (solo instala `@tauri-apps/cli`)
- `fnm exec --using=24 -- npm.cmd run dev`
- `fnm exec --using=24 -- npm.cmd run build`

El icono fuente es `apps/desktop/icons/app-icon.png`; el resto se genera con `npx tauri icon`.

## Convenciones

- Texto de la UI en inglés; comentarios y documentación en español.
- Identificadores de código en inglés.
- Llamadas WinRT bloqueantes (`.get()`) solo dentro del hilo `media-worker`, nunca en el hilo de
  la UI ni en comandos de Tauri.
- Errores de WinRT: no hacer `panic`; registrar con `eprintln!` y seguir (el widget no debe
  cerrarse porque una app de música se porte mal).
- Plataforma objetivo: solo Windows 10 1809+ / 11.
