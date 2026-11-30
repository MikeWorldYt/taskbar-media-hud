// Sin consola en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod events;
mod reveal;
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
            reveal::make_non_activating(&main);
            main.show()?;

            // El gato: escucha el audio solo mientras el panel está abierto.
            let handle = app.handle().clone();
            let beat = audio_beat::spawn(move |strength| {
                let _ = handle.emit(events::BEAT, strength);
            });

            let reveal = reveal::Reveal::default();
            reveal::spawn(main, reveal.clone(), move |open| beat.set_active(open));
            tray::build(app, reveal)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::toggle_play_pause,
            commands::next_track,
            commands::previous_track,
            commands::cycle_source,
            commands::seek,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar win-reprod");
}
