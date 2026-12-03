//! Comandos que la UI llama con `invoke`.
//! Mantener en sincronía con `ui/js/api.js` y con `spec/spec.md`.

use media_core::{Command, MediaHandle};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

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

#[tauri::command]
pub fn toggle_shuffle(media: State<MediaHandle>) -> Result<(), String> {
    send(&media, Command::ToggleShuffle)
}

#[tauri::command]
pub fn cycle_repeat(media: State<MediaHandle>) -> Result<(), String> {
    send(&media, Command::CycleRepeat)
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
pub fn set_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    apply_settings(&app, settings)
}

/// Sanea, aplica, avisa a las ventanas y guarda. También lo usa la bandeja.
pub fn apply_settings(app: &AppHandle, settings: Settings) -> Result<(), String> {
    let store = app.state::<settings::Store>();
    let applied = store.set(settings);
    app.state::<BeatGate>().set_tuning(applied.tuning);
    let reveal = app.state::<Reveal>();
    reveal.set_position(applied.position);
    reveal.set_pinned(applied.keep_open);
    crate::tray::set_pinned(app, applied.keep_open);
    crate::autostart::set(applied.launch_at_startup);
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

/// Aleatorio y repetir leídos de la página de YouTube Music (ver `app_focus::page`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageControls {
    shuffle: bool,
    repeat: Option<&'static str>,
}

/// Desde JS: `invoke("page_controls")`. Para navegadores, que no los pasan a GSMTC.
#[tauri::command]
pub async fn page_controls() -> Result<PageControls, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let c = app_focus::page_controls();
        PageControls {
            shuffle: c.shuffle,
            repeat: c.repeat,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Desde JS: `invoke("press_page_control", { control: "shuffle" | "repeat" })`.
/// `false` si no encontró el botón.
#[tauri::command]
pub async fn press_page_control(control: String) -> Result<bool, String> {
    let control = match control.as_str() {
        "shuffle" => app_focus::PageControl::Shuffle,
        "repeat" => app_focus::PageControl::Repeat,
        other => return Err(format!("control desconocido: {other}")),
    };
    tauri::async_runtime::spawn_blocking(move || app_focus::press_page_control(control))
        .await
        .map_err(|e| e.to_string())
}
