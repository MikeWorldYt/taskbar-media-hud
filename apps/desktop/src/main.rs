// Sin consola en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;
mod tray;
mod window;

use tauri::{Emitter, Manager};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let media = media_core::spawn(move |state| {
                let _ = handle.emit(events::MEDIA_STATE, state);
            });
            app.manage(media);

            let main = window::main(app.handle())?;
            window::dock_above_taskbar(&main)?;
            main.show()?;

            tray::build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::toggle_play_pause,
            commands::next_track,
            commands::previous_track,
            commands::cycle_source,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar win-reprod");
}
