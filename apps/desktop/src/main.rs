// Sin consola en release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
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
            let store = settings::Store::load(app.handle());
            let initial = store.get();
            let tuning = initial.tuning;
            autostart::set(initial.launch_at_startup);
            app.manage(store);

            let main = window::main(app.handle())?;
            reveal::make_non_activating(&main);
            main.show()?;

            // El gato: escucha mientras suena música (aunque el panel esté cerrado,
            // para que al abrirlo ya lleve el ritmo) o con los ajustes a la vista.
            let handle = app.handle().clone();
            let listener = audio_beat::spawn(tuning, move |beat| {
                let _ = handle.emit(events::BEAT, beat);
            });
            let gate = beat::BeatGate::new(listener);
            app.manage(gate.clone());

            let handle = app.handle().clone();
            let playing = gate.clone();
            let media = media_core::spawn(move |state| {
                playing.set_playing(state.playing);
                let _ = handle.emit(events::MEDIA_STATE, state);
            });
            app.manage(media);

            let reveal = reveal::Reveal::default();
            reveal.set_position(initial.position);
            reveal.set_pinned(initial.keep_open);
            app.manage(reveal.clone());
            reveal::spawn(main, reveal.clone(), move |open| gate.set_panel_open(open));
            tray::build(app, initial.keep_open)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::toggle_play_pause,
            commands::next_track,
            commands::previous_track,
            commands::cycle_source,
            commands::toggle_shuffle,
            commands::cycle_repeat,
            commands::seek,
            commands::get_settings,
            commands::set_settings,
            commands::get_lyrics,
            commands::focus_source,
            commands::page_controls,
            commands::press_page_control,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar taskbar-media-hud");
}
