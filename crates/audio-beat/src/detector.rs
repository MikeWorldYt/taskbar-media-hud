//! Detector de golpes por energía en graves.
//!
//! 1. Mezcla a mono y pasa un filtro paso bajo (~150 Hz) para quedarse con el
//!    bombo y el bajo.
//! 2. Mide la energía en bloques de 20 ms.
//! 3. Hay golpe si la energía del bloque sube, supera `SENSITIVITY` veces la
//!    media del último segundo y han pasado al menos 120 ms desde el anterior.

use std::collections::VecDeque;
use std::f32::consts::TAU;

const BLOCK_SECS: f32 = 0.02;
/// Bloques de historia: 50 × 20 ms = 1 s.
const HISTORY: usize = 50;
/// Separación mínima entre golpes: 6 × 20 ms = 120 ms.
const MIN_GAP_BLOCKS: u32 = 6;
const SENSITIVITY: f32 = 1.5;
const CUTOFF_HZ: f32 = 150.0;
/// Por debajo de esto se considera silencio.
const SILENCE: f32 = 1e-6;

pub struct Detector {
    channels: usize,
    block_len: usize,
    alpha: f32,
    lowpass: f32,
    frame_sum: f32,
    frame_len: usize,
    energy_sum: f32,
    block_fill: usize,
    previous: f32,
    history: VecDeque<f32>,
    since_beat: u32,
}

impl Detector {
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        Self {
            channels: channels.max(1),
            block_len: ((sample_rate * BLOCK_SECS) as usize).max(1),
            alpha: 1.0 - (-TAU * CUTOFF_HZ / sample_rate).exp(),
            lowpass: 0.0,
            frame_sum: 0.0,
            frame_len: 0,
            energy_sum: 0.0,
            block_fill: 0,
            previous: 0.0,
            history: VecDeque::with_capacity(HISTORY),
            since_beat: MIN_GAP_BLOCKS,
        }
    }

    /// Procesa muestras intercaladas. Devuelve la fuerza (0–1) del golpe más
    /// fuerte encontrado en este trozo, si hubo alguno.
    pub fn push(&mut self, samples: impl Iterator<Item = f32>) -> Option<f32> {
        let mut beat: Option<f32> = None;
        for s in samples {
            self.frame_sum += s;
            self.frame_len += 1;
            if self.frame_len < self.channels {
                continue;
            }
            let mono = self.frame_sum / self.channels as f32;
            self.frame_sum = 0.0;
            self.frame_len = 0;

            self.lowpass += self.alpha * (mono - self.lowpass);
            self.energy_sum += self.lowpass * self.lowpass;
            self.block_fill += 1;

            if self.block_fill >= self.block_len {
                if let Some(b) = self.end_block() {
                    beat = Some(beat.map_or(b, |prev| prev.max(b)));
                }
            }
        }
        beat
    }

    fn end_block(&mut self) -> Option<f32> {
        let energy = self.energy_sum / self.block_fill as f32;
        self.energy_sum = 0.0;
        self.block_fill = 0;
        self.since_beat = self.since_beat.saturating_add(1);

        let average = if self.history.is_empty() {
            0.0
        } else {
            self.history.iter().sum::<f32>() / self.history.len() as f32
        };
        let rising = energy > self.previous;
        self.previous = energy;

        let hit = self.history.len() >= HISTORY / 2
            && energy > SILENCE
            && rising
            && energy > average * SENSITIVITY
            && self.since_beat >= MIN_GAP_BLOCKS;

        if self.history.len() == HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(energy);

        if !hit {
            return None;
        }
        self.since_beat = 0;
        let ratio = energy / average.max(f32::MIN_POSITIVE);
        Some((ratio / (2.0 * SENSITIVITY)).min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    /// Audio estéreo con un "bombo" (seno de 60 Hz que decae) cada `period` segundos.
    fn kicks(seconds: f32, period: f32) -> Vec<f32> {
        let frames = (seconds * RATE) as usize;
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f32 / RATE;
            let since = t % period;
            let kick = if since < 0.08 {
                (TAU * 60.0 * since).sin() * (1.0 - since / 0.08) * 0.8
            } else {
                0.0
            };
            // Un poco de fondo constante, como en una canción real.
            let pad = (TAU * 90.0 * t).sin() * 0.05;
            let s = kick + pad;
            out.push(s);
            out.push(s);
        }
        out
    }

    fn count_beats(samples: &[f32]) -> usize {
        let mut d = Detector::new(RATE, 2);
        // Trozos de 10 ms, como los que entrega WASAPI.
        samples.chunks(960).filter(|c| d.push(c.iter().copied()).is_some()).count()
    }

    #[test]
    fn detecta_un_bombo_a_120_bpm() {
        // 6 s a 120 bpm = 12 golpes; el primer medio segundo llena la historia.
        let beats = count_beats(&kicks(6.0, 0.5));
        assert!((10..=12).contains(&beats), "golpes detectados: {beats}");
    }

    #[test]
    fn el_silencio_no_da_golpes() {
        assert_eq!(count_beats(&vec![0.0; (RATE * 4.0) as usize * 2]), 0);
    }

    #[test]
    fn un_tono_constante_no_da_golpes() {
        let tone: Vec<f32> = (0..(RATE * 4.0) as usize)
            .flat_map(|i| {
                let s = (TAU * 80.0 * i as f32 / RATE).sin() * 0.5;
                [s, s]
            })
            .collect();
        assert_eq!(count_beats(&tone), 0);
    }
}
