//! Imprime los golpes que detecta en el audio del sistema.
//!
//! `cargo run -p audio-beat --example listen -- 10` (segundos, por defecto 10)

use std::time::{Duration, Instant};

fn main() {
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let start = Instant::now();
    let beat = audio_beat::spawn(move |strength| {
        let bar = "#".repeat((strength * 20.0) as usize);
        println!("{:>6.2}s  {strength:.2}  {bar}", start.elapsed().as_secs_f32());
    });
    beat.set_active(true);
    std::thread::sleep(Duration::from_secs(seconds));
}
