// Sin consola en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod beat;
mod commands;
mod events;
mod reveal;
mod settings;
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

            let store = settings::Store::load(app.handle());
            let initial = store.get();
            let tuning = initial.tuning;
            app.manage(store);

            let main = window::main(app.handle())?;
            reveal::make_non_activating(&main);
            main.show()?;

            // El gato: escucha el audio solo con el panel abierto o los ajustes a la vista.
            let handle = app.handle().clone();
            let listener = audio_beat::spawn(tuning, move |beat| {
                let _ = handle.emit(events::BEAT, beat);
            });
            let gate = beat::BeatGate::new(listener);
            app.manage(gate.clone());

            let reveal = reveal::Reveal::default();
            reveal.set_position(initial.position);
            app.manage(reveal.clone());
            reveal::spawn(main, reveal.clone(), move |open| gate.set_panel_open(open));
            tray::build(app, reveal)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::toggle_play_pause,
            commands::next_track,
            commands::previous_track,
            commands::cycle_source,
            commands::seek,
            commands::get_settings,
            commands::set_settings,
            commands::get_lyrics,
            commands::focus_source,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar taskbar-media-hud");
}
