//! `media-core`: controla la reproducción de cualquier app de Windows a través de
//! GSMTC (Global System Media Transport Controls).
//!
//! No depende de ninguna UI. Quien lo use recibe el estado por un callback y
//! manda órdenes con [`MediaHandle`].
//!
//! ```ignore
//! let media = media_core::spawn(|state| println!("{}", state.title));
//! media.toggle_play_pause();
//! ```

mod command;
mod state;
mod thumbnail;
mod worker;

pub use command::Command;
pub use state::{MediaState, Repeat};

use std::sync::mpsc::{self, Sender};

/// Manejador para mandar órdenes al hilo de medios. Barato de clonar.
#[derive(Clone)]
pub struct MediaHandle {
    tx: Sender<Command>,
}

impl MediaHandle {
    /// Envía una orden. Devuelve `false` si el hilo de medios ya terminó.
    pub fn send(&self, cmd: Command) -> bool {
        self.tx.send(cmd).is_ok()
    }

    pub fn toggle_play_pause(&self) -> bool {
        self.send(Command::TogglePlayPause)
    }

    pub fn next(&self) -> bool {
        self.send(Command::Next)
    }

    pub fn previous(&self) -> bool {
        self.send(Command::Previous)
    }

    pub fn cycle_source(&self) -> bool {
        self.send(Command::CycleSource)
    }

    pub fn seek(&self, position_ms: u64) -> bool {
        self.send(Command::Seek { position_ms })
    }
}

/// Arranca el hilo de medios. `on_change` se llama (desde ese hilo) cada vez
/// que cambia el estado, y una vez al principio.
pub fn spawn<F>(on_change: F) -> MediaHandle
where
    F: FnMut(&MediaState) + Send + 'static,
{
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("media-worker".into())
        .spawn(move || {
            if let Err(e) = worker::run(rx, on_change) {
                eprintln!("media-worker terminó con error: {e:?}");
            }
        })
        .expect("no se pudo crear el hilo media-worker");
    MediaHandle { tx }
}
