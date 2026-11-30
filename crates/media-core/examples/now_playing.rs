//! Imprime lo que suena ahora (útil para depurar).
//!
//! `cargo run -p media-core --example now_playing`

use std::sync::mpsc;
use std::time::Duration;

fn main() {
    let (tx, rx) = mpsc::channel();
    let _media = media_core::spawn(move |s| {
        let _ = tx.send(s.clone());
    });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(s) => println!(
            "{} — {} ({:?}) sonando={} {}/{} ms",
            s.title, s.artist, s.source, s.playing, s.position_ms, s.duration_ms
        ),
        Err(_) => println!("sin respuesta de GSMTC"),
    }
}
