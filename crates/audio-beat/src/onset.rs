//! Envolvente de "onsets" (ataques) en 4 bandas.
//!
//! El audio se parte en graves (bombo, bajo), medios-bajos, medios (caja,
//! voces) y agudos (platillos). Para cada bloque de `BLOCK_SECS` se mide
//! cuánto sube la amplitud de cada banda (solo subidas), relativa a su nivel
//! habitual, y se suman. Un golpe de batería da un pico; un sonido sostenido da 0.
//!
//! Es lineal dentro de cada banda a propósito: un bombo fuerte pesa más que una
//! nota de bajo floja, para que la fase se enganche al bombo.

use std::f32::consts::TAU;

pub const BLOCK_SECS: f64 = 0.01;
/// Cortes entre bandas, en Hz.
const SPLITS_HZ: [f32; 3] = [150.0, 600.0, 2500.0];
/// Peso de cada banda: graves un poco más, porque el bombo marca el pulso.
const WEIGHTS: [f32; 4] = [1.5, 1.0, 1.0, 0.7];
/// Suavizado de la energía (dos pasos en cascada): quita el rizado de los tonos
/// sin borrar los ataques.
const ENVELOPE_HZ: f32 = 20.0;
/// Constante de tiempo del nivel habitual de cada banda, en bloques (~1 s).
const LEVEL_BLOCKS: f32 = 100.0;
/// Potencia por debajo de la cual una banda se considera en silencio.
const SILENCE: f32 = 1e-7;
/// Subidas menores que esta fracción de la amplitud se ignoran (rizado, ruido).
const RISE_FLOOR: f32 = 0.05;

/// Onset de un bloque: el total y la parte de graves y de medios-agudos (sin
/// pesos, cada banda relativa a su nivel habitual) para distinguir bombo y caja.
#[derive(Debug, Default, Clone, Copy)]
pub struct Onset {
    pub total: f32,
    pub low: f32,
    pub high: f32,
    /// Graves y medios-bajos (bombo, bajo, cuerpo de la caja), sin los platillos: sirve
    /// para elegir el pulso de la batería y no el de los hi-hats, que va al doble.
    pub body: f32,
}

#[derive(Default, Clone, Copy)]
struct Band {
    env1: f32,
    env: f32,
    prev_amp: f32,
    level: f32,
}

pub struct OnsetEnvelope {
    channels: usize,
    frame_sum: f32,
    frame_len: usize,
    split_alpha: [f32; 3],
    lows: [f32; 3],
    env_alpha: f32,
    bands: [Band; 4],
    block_len: usize,
    block_fill: usize,
}

impl OnsetEnvelope {
    pub fn new(sample_rate: f32, channels: usize) -> Self {
        let alpha = |hz: f32| 1.0 - (-TAU * hz / sample_rate).exp();
        Self {
            channels: channels.max(1),
            frame_sum: 0.0,
            frame_len: 0,
            split_alpha: SPLITS_HZ.map(alpha),
            lows: [0.0; 3],
            env_alpha: alpha(ENVELOPE_HZ),
            bands: [Band::default(); 4],
            block_len: ((sample_rate as f64 * BLOCK_SECS) as usize).max(1),
            block_fill: 0,
        }
    }

    /// Procesa muestras intercaladas y llama a `on_block` con el onset de cada bloque completo.
    pub fn push(&mut self, samples: impl Iterator<Item = f32>, mut on_block: impl FnMut(Onset)) {
        for s in samples {
            self.frame_sum += s;
            self.frame_len += 1;
            if self.frame_len < self.channels {
                continue;
            }
            let mono = self.frame_sum / self.channels as f32;
            self.frame_sum = 0.0;
            self.frame_len = 0;

            for (low, a) in self.lows.iter_mut().zip(self.split_alpha) {
                *low += a * (mono - *low);
            }
            let [l1, l2, l3] = self.lows;
            let signals = [l1, l2 - l1, l3 - l2, mono - l3];
            for (band, x) in self.bands.iter_mut().zip(signals) {
                band.env1 += self.env_alpha * (x * x - band.env1);
                band.env += self.env_alpha * (band.env1 - band.env);
            }

            self.block_fill += 1;
            if self.block_fill >= self.block_len {
                self.block_fill = 0;
                on_block(self.end_block());
            }
        }
    }

    fn end_block(&mut self) -> Onset {
        let mut onset = Onset::default();
        for (i, (band, w)) in self.bands.iter_mut().zip(WEIGHTS).enumerate() {
            let amp = if band.env < SILENCE {
                0.0
            } else {
                band.env.sqrt()
            };
            let rise = amp - band.prev_amp;
            band.prev_amp = amp;
            band.level += (amp - band.level) / LEVEL_BLOCKS;
            if amp > 0.0 && rise > RISE_FLOOR * amp {
                let rel = rise / band.level.max(amp * 0.1);
                onset.total += w * rel;
                match i {
                    0 => onset.low += rel,
                    2 | 3 => onset.high += rel,
                    _ => {}
                }
                if i < 2 {
                    onset.body += w * rel;
                }
            }
        }
        onset
    }
}
