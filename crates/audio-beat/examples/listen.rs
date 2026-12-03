//! Imprime los pulsos que detecta en el audio del sistema, con el intervalo y el bpm.
//!
//! `cargo run -p audio-beat --example listen -- 15` (segundos, por defecto 15)

use std::time::{Duration, Instant};

fn main() {
    let seconds: u64 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(15);
    let start = Instant::now();
    let mut last: Option<f32> = None;
    let beat = audio_beat::spawn(Default::default(), move |b| {
        let confidence = b.confidence;
        let kind = if b.kick { "bombo" } else { "caja " };
        let t = start.elapsed().as_secs_f32();
        let (gap, bpm) = match last {
            Some(prev) => (t - prev, 60.0 / (t - prev)),
            None => (0.0, 0.0),
        };
        last = Some(t);
        println!(
            "{t:>6.2}s  +{gap:.3}s  {bpm:>5.1} bpm  {kind}  tiempo {}  confianza {confidence:.2}",
            b.bar_beat + 1
        );
    });
    beat.set_active(true);
    std::thread::sleep(Duration::from_secs(seconds));
}
