//! Comandos que la UI llama con `invoke`.
//! Mantener en sincronía con `ui/js/api.js` y con `spec/spec.md`.

use media_core::{Command, MediaHandle};
use tauri::{AppHandle, Emitter, State};

use crate::beat::BeatGate;
use crate::events;
use crate::reveal::Reveal;
use crate::settings::{self, Settings};

fn send(media: &MediaHandle, cmd: Command) -> Result<(), String> {
    if media.send(cmd) {
        Ok(())
    } else {
        Err("el hilo de medios no está corriendo".into())
    }
}

#[tauri::command]
pub fn toggle_play_pause(media: State<MediaHandle>) -> Result<(), String> {
    send(&media, Command::TogglePlayPause)
}

#[tauri::command]
pub fn next_track(media: State<MediaHandle>) -> Result<(), String> {
    send(&media, Command::Next)
}

#[tauri::command]
pub fn previous_track(media: State<MediaHandle>) -> Result<(), String> {
    send(&media, Command::Previous)
}

#[tauri::command]
pub fn cycle_source(media: State<MediaHandle>) -> Result<(), String> {
    send(&media, Command::CycleSource)
}

/// Desde JS: `invoke("seek", { positionMs })`.
#[tauri::command]
pub fn seek(media: State<MediaHandle>, position_ms: u64) -> Result<(), String> {
    send(&media, Command::Seek { position_ms })
}

#[tauri::command]
pub fn get_settings(store: State<settings::Store>) -> Settings {
    store.get()
}

/// Desde JS: `invoke("set_settings", { settings })`. Se aplica al momento,
/// se avisa a todas las ventanas con `settings-changed` y se guarda en disco.
/// Los campos que faltan toman su valor por defecto (`{}` restablece).
#[tauri::command]
pub fn set_settings(
    app: AppHandle,
    store: State<settings::Store>,
    gate: State<BeatGate>,
    reveal: State<Reveal>,
    settings: Settings,
) -> Result<(), String> {
    let applied = store.set(settings);
    gate.set_tuning(applied.tuning);
    reveal.set_position(applied.position);
    if let Err(e) = app.emit(events::SETTINGS_CHANGED, &applied) {
        eprintln!("ajustes: no se pudo avisar a la UI: {e}");
    }
    store
        .save()
        .map_err(|e| format!("no se pudieron guardar los ajustes: {e}"))
}

/// Desde JS: `invoke("get_lyrics", { query: { title, artist, album, durationMs } })`.
/// Consulta LRCLIB en un hilo aparte; `null` si no hay letra.
#[tauri::command]
pub async fn get_lyrics(query: lyrics::Query) -> Result<Option<lyrics::Lyrics>, String> {
    tauri::async_runtime::spawn_blocking(move || lyrics::fetch(&query))
        .await
        .map_err(|e| e.to_string())?
}

/// Desde JS: `invoke("focus_source", { source, title })`. Trae al frente la app
/// (y la pestaña del navegador) donde suena la pista. `false` si no la encontró.
#[tauri::command]
pub async fn focus_source(source: Option<String>, title: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || app_focus::focus(source.as_deref(), &title))
        .await
        .map_err(|e| e.to_string())
}
