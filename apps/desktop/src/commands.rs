//! Comandos que la UI llama con `invoke`.
//! Mantener en sincronía con `ui/js/api.js` y con `spec/spec.md`.

use media_core::{Command, MediaHandle};
use tauri::State;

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
