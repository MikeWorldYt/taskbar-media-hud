//! Seguidor de tempo: convierte la envolvente de onsets en un pulso estable.
//!
//! 1. Guarda los últimos `WINDOW_SECS` de onsets (un valor cada 10 ms).
//! 2. Cada `REESTIMATE_SECS` calcula la autocorrelación y elige el periodo
//!    (dentro del rango de `Tuning`) que más se repite, también en sus múltiplos
//!    (así no se engancha a 2/3 o 3/4 del tempo), con preferencia suave por
//!    tempos cercanos al preferido para no confundir 75 con 150 bpm.
//! 3. Busca la fase: el desfase que mejor cae sobre los picos de onset.
//! 4. Un reloj emite un pulso en cada periodo previsto, adelantado `Tuning::offset_ms`
//!    para compensar lo que tarda el aviso en llegar a la pantalla. Cada
//!    estimación corrige el reloj suavemente (o de golpe si cambió la canción).
//!
//! Así el gato golpea parejo aunque se pierda un bombo o haya notas de bajo a
//! contratiempo.

use std::collections::VecDeque;

use std::sync::{Arc, Mutex};

use crate::onset::{Onset, OnsetEnvelope, BLOCK_SECS};
use crate::{Beat, Tuning};

const WINDOW_SECS: f64 = 6.0;
const MIN_HISTORY_SECS: f64 = 3.0;
const REESTIMATE_SECS: f64 = 0.25;
/// Anchura de la preferencia por el tempo preferido, en octavas.
const PRIOR_OCTAVES: f64 = 1.0;
/// Múltiplos del periodo que se puntúan al elegir el tempo.
const HARMONICS: usize = 4;
/// Tiempo que se mantiene el último tempo cuando las estimaciones no son fiables.
const HOLD_SECS: f64 = 2.0;
/// Si la fase prevista y la medida difieren más que esto (fracción del periodo), se salta.
const SNAP_FRACTION: f64 = 0.25;
/// Cuánto se corrige la fase en cada estimación cuando la diferencia es pequeña.
const PHASE_GAIN: f64 = 0.5;

/// Ventana alrededor de cada pulso pasado para medir su golpe (ver `is_kick`).
const KIND_WINDOW_SECS: f64 = 0.06;
/// Diferencia mínima de "parte de graves" entre pulsos pares e impares para
/// decir que unos son de bombo y otros de caja.
const KICK_CONTRAST: f32 = 0.12;
/// Sin contraste, es bombo si los graves son al menos esta parte del golpe.
const KICK_SHARE: f32 = 0.6;

fn blocks(secs: f64) -> f64 {
    secs / BLOCK_SECS
}

struct Clock {
    /// Periodo en bloques.
    period: f64,
    /// Instante (en bloques) del próximo pulso.
    next: f64,
    confidence: f64,
    last_emit: f64,
    /// Salto de fase pedido en la estimación anterior; se aplica solo si la siguiente lo confirma.
    pending_snap: Option<f64>,
}

pub struct BeatTracker {
    onsets: OnsetEnvelope,
    scratch: Vec<Onset>,
    history: VecDeque<f32>,
    /// Graves y medios-agudos de cada bloque, en paralelo a `history`.
    bands: VecDeque<(f32, f32)>,
    window: usize,
    /// Bloques procesados en total.
    block: u64,
    since_estimate: u32,
    /// Bloques seguidos sin una estimación fiable.
    unsure_blocks: u32,
    clock: Option<Clock>,
    shared: Arc<Mutex<Tuning>>,
    tuning: Tuning,
}

impl BeatTracker {
    pub fn new(sample_rate: f32, channels: usize, shared: Arc<Mutex<Tuning>>) -> Self {
        let tuning = shared.lock().map(|t| *t).unwrap_or_default();
        let window = blocks(WINDOW_SECS) as usize;
        Self {
            onsets: OnsetEnvelope::new(sample_rate, channels),
            scratch: Vec::with_capacity(64),
            history: VecDeque::with_capacity(window),
            bands: VecDeque::with_capacity(window),
            window,
            block: 0,
            since_estimate: 0,
            unsure_blocks: 0,
            clock: None,
            shared,
            tuning,
        }
    }

    /// Procesa muestras intercaladas. Devuelve el pulso si en este trozo tocaba uno.
    pub fn push(&mut self, samples: impl Iterator<Item = f32>) -> Option<Beat> {
        if let Ok(t) = self.shared.try_lock() {
            self.tuning = *t;
        }
        let scratch = &mut self.scratch;
        self.onsets.push(samples, |o| scratch.push(o));

        let mut beat = None;
        let onsets = std::mem::take(&mut self.scratch);
        for &o in &onsets {
            if let Some(confidence) = self.on_block(o) {
                let bpm = self
                    .clock
                    .as_ref()
                    .map_or(0.0, |c| 60.0 / (c.period * BLOCK_SECS));
                beat = Some(Beat {
                    confidence,
                    bpm: bpm as f32,
                    kick: self.is_kick(),
                });
            }
        }
        self.scratch = onsets;
        self.scratch.clear();
        beat
    }

    /// Tempo actual en bpm, si hay uno fiable.
    #[cfg(test)]
    pub fn bpm(&self) -> Option<f64> {
        self.clock.as_ref().map(|c| 60.0 / (c.period * BLOCK_SECS))
    }

    fn now(&self) -> f64 {
        self.block as f64 - 1.0
    }

    /// Si el pulso que acaba de salir es de bombo. No se puede mirar el golpe
    /// actual (el pulso sale antes de que llegue), así que se comparan los
    /// pulsos pasados: los pares (2, 4, 6 atrás, que caen como este) contra los
    /// impares. Así un bajo constante, que sube los graves en todos, no cuenta.
    fn is_kick(&self) -> bool {
        let Some(clock) = self.clock.as_ref() else {
            return false;
        };
        let lead = blocks(self.tuning.offset_ms as f64 / 1000.0);
        let half = blocks(KIND_WINDOW_SECS);
        let last = self.bands.len() as f64 - 1.0;
        // Parte de graves (0–1) del golpe `k` pulsos atrás.
        let share = |k: f64| -> Option<f32> {
            let center = last + lead - k * clock.period;
            if center - half < 0.0 {
                return None;
            }
            let (from, to) = ((center - half) as usize, (center + half).min(last) as usize);
            let (low, high) = self
                .bands
                .range(from..=to)
                .fold((0.0f32, 0.0f32), |(l, h), &(bl, bh)| (l.max(bl), h.max(bh)));
            (low + high > 0.0).then(|| low / (low + high))
        };
        let mean = |ks: [f64; 3]| {
            let v: Vec<f32> = ks.into_iter().filter_map(share).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
        };
        match (mean([2.0, 4.0, 6.0]), mean([1.0, 3.0, 5.0])) {
            (Some(same), Some(other)) if (same - other).abs() >= KICK_CONTRAST => same > other,
            // Bombo en todos los tiempos (four-on-the-floor) o sin contraste claro.
            (Some(same), _) => same >= KICK_SHARE,
            _ => false,
        }
    }

    fn on_block(&mut self, onset: Onset) -> Option<f32> {
        if self.history.len() == self.window {
            self.history.pop_front();
            self.bands.pop_front();
        }
        self.history.push_back(onset.total);
        self.bands.push_back((onset.low, onset.high));
        self.block += 1;
        self.since_estimate += 1;

        if self.history.len() as f64 >= blocks(MIN_HISTORY_SECS)
            && self.since_estimate as f64 >= blocks(REESTIMATE_SECS)
        {
            self.since_estimate = 0;
            self.estimate();
        }
        self.tick()
    }

    fn tick(&mut self) -> Option<f32> {
        let now = self.now();
        let lead = blocks(self.tuning.offset_ms as f64 / 1000.0);
        let clock = self.clock.as_mut()?;
        if now + lead < clock.next {
            return None;
        }
        // Tras un salto de fase no se emiten dos pulsos casi seguidos.
        let emit = now - clock.last_emit >= 0.5 * clock.period;
        while now + lead >= clock.next {
            clock.next += clock.period;
        }
        if !emit {
            return None;
        }
        clock.last_emit = now;
        Some(clock.confidence.clamp(0.0, 1.0) as f32)
    }

    fn estimate(&mut self) {
        let Some((period, confidence)) = self.estimate_period() else {
            // Un momento de duda (un puente, un silencio corto) no para al gato:
            // sigue con el último tempo hasta `HOLD_SECS` de dudas seguidas.
            self.unsure_blocks += blocks(REESTIMATE_SECS) as u32;
            if self.unsure_blocks as f64 >= blocks(HOLD_SECS) {
                self.clock = None;
            }
            return;
        };
        self.unsure_blocks = 0;
        let target = self.estimate_next_beat(period);

        match self.clock.as_mut() {
            None => {
                self.clock = Some(Clock {
                    period,
                    next: target,
                    confidence,
                    last_emit: f64::MIN,
                    pending_snap: None,
                });
            }
            Some(c) => {
                if ((period - c.period) / c.period).abs() < 0.04 {
                    c.period = 0.8 * c.period + 0.2 * period;
                } else {
                    c.period = period;
                }
                // Diferencia de fase, llevada a [-P/2, P/2].
                let mut diff = target - c.next;
                diff -= c.period * (diff / c.period).round();
                if diff.abs() <= SNAP_FRACTION * c.period {
                    c.next += PHASE_GAIN * diff;
                    c.pending_snap = None;
                } else {
                    // Un salto grande (cambio de canción) debe repetirse dos veces seguidas:
                    // así un bombo perdido o una nota suelta no desfasa al gato.
                    let confirmed = c
                        .pending_snap
                        .is_some_and(|prev| (prev - diff).abs() <= 0.15 * c.period);
                    if confirmed {
                        c.next += diff;
                        c.pending_snap = None;
                    } else {
                        c.pending_snap = Some(diff);
                    }
                }
                c.confidence = confidence;
            }
        }
    }

    /// Periodo (en bloques, con decimales) y confianza.
    fn estimate_period(&self) -> Option<(f64, f64)> {
        let n = self.history.len();
        let mean = self.history.iter().map(|&v| v as f64).sum::<f64>() / n as f64;
        let x: Vec<f64> = self.history.iter().map(|&v| v as f64 - mean).collect();
        let r0: f64 = x.iter().map(|v| v * v).sum();
        if r0 < 1e-9 {
            return None;
        }

        let min_lag = blocks(60.0 / self.tuning.max_bpm as f64).floor() as usize;
        let max_lag = blocks(60.0 / self.tuning.min_bpm as f64).ceil() as usize;
        let acf = |lag: usize| -> f64 {
            let s: f64 = (lag..n).map(|t| x[t] * x[t - lag]).sum();
            s / r0 * n as f64 / (n - lag) as f64
        };
        // Hasta 4 veces el periodo más largo, para puntuar los múltiplos.
        let top = (HARMONICS * (max_lag + 1)).min(n - 1);
        let r: Vec<f64> = (0..=top)
            .map(|lag| if lag == 0 { 1.0 } else { acf(lag) })
            .collect();
        let at = |lag: usize| r[lag];

        let prior = |lag: usize| {
            let bpm = 60.0 / (lag as f64 * BLOCK_SECS);
            let oct = (bpm / self.tuning.preferred_bpm as f64).log2() / PRIOR_OCTAVES;
            (-0.5 * oct * oct).exp()
        };
        // El tempo verdadero se repite en 2×, 3× y 4× su periodo; uno falso (p. ej.
        // 2/3 del verdadero) solo en algunos. Se suman esos picos, pesando menos los lejanos.
        let comb = |lag: usize| {
            let (mut sum, mut weights) = (0.0, 0.0);
            for k in 1..=HARMONICS {
                let centre = k * lag;
                let slack = k / 2; // el periodo real tiene decimales: el error crece con k
                if centre + slack > top {
                    break;
                }
                let peak = (centre - slack..=centre + slack)
                    .map(at)
                    .fold(f64::MIN, f64::max);
                let w = 1.0 / k as f64;
                sum += w * peak;
                weights += w;
            }
            sum / weights
        };
        let best = (min_lag..=max_lag)
            .max_by(|&a, &b| (comb(a) * prior(a)).total_cmp(&(comb(b) * prior(b))))?;

        let confidence = at(best);
        if confidence < self.tuning.min_confidence as f64 {
            return None;
        }

        // Interpolación parabólica para un periodo con decimales.
        let (y0, y1, y2) = (at(best - 1), at(best), at(best + 1));
        let denom = y0 - 2.0 * y1 + y2;
        let delta = if denom.abs() > 1e-12 {
            (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        Some((best as f64 + delta, confidence))
    }

    /// Instante (en bloques) del próximo pulso según la fase medida.
    fn estimate_next_beat(&self, period: f64) -> f64 {
        let n = self.history.len();
        let steps = period.ceil() as usize;
        let score = |phase: usize| -> f32 {
            let mut sum = 0.0;
            let mut k = 0.0;
            loop {
                let back = (phase as f64 + k * period).round() as usize;
                if back >= n {
                    break sum;
                }
                sum += self.history[n - 1 - back];
                k += 1.0;
            }
        };
        let phase = (0..steps)
            .max_by(|&a, &b| score(a).total_cmp(&score(b)))
            .unwrap_or(0);

        let now = self.now();
        let mut next = now - phase as f64 + period;
        while next <= now {
            next += period;
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const RATE: f32 = 48_000.0;
    /// 10 ms de audio estéreo: un bloque por trozo, así el índice del trozo es el tiempo.
    const CHUNK: usize = 960;

    /// Golpe grave: seno de 60 Hz que decae en 80 ms.
    fn kick(since: f32, amp: f32) -> f32 {
        if (0.0..0.08).contains(&since) {
            (TAU * 60.0 * since).sin() * (1.0 - since / 0.08) * amp
        } else {
            0.0
        }
    }

    /// Genera audio estéreo; `f(t)` da la muestra en el segundo `t`.
    fn render(seconds: f32, f: impl Fn(f32) -> f32) -> Vec<f32> {
        (0..(seconds * RATE) as usize)
            .flat_map(|i| {
                let s = f(i as f32 / RATE);
                [s, s]
            })
            .collect()
    }

    /// Instantes (en s) de los pulsos emitidos.
    fn beats(samples: &[f32]) -> (Vec<f64>, BeatTracker) {
        let mut t = BeatTracker::new(RATE, 2, Default::default());
        let times = samples
            .chunks(CHUNK)
            .enumerate()
            .filter_map(|(i, c)| t.push(c.iter().copied()).map(|_| i as f64 * BLOCK_SECS))
            .collect();
        (times, t)
    }

    fn intervals_after(times: &[f64], from: f64) -> Vec<f64> {
        let tail: Vec<f64> = times.iter().copied().filter(|&t| t >= from).collect();
        tail.windows(2).map(|w| w[1] - w[0]).collect()
    }

    /// Fondo grave suave y constante, como en una canción.
    fn pad(t: f32) -> f32 {
        (TAU * 90.0 * t).sin() * 0.05
    }

    #[test]
    fn pulso_parejo_y_en_fase_a_120_bpm() {
        let period = 0.5;
        let offset = 0.13;
        let audio = render(12.0, |t| {
            let since = (t - offset).rem_euclid(period);
            kick(since, 0.8) + pad(t)
        });
        let (times, tracker) = beats(&audio);

        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 120.0).abs() < 2.0, "bpm = {bpm}");

        let iv = intervals_after(&times, 5.0);
        assert!(iv.len() >= 10, "pulsos tras 5 s: {}", iv.len());
        for d in &iv {
            assert!(
                (d - period as f64).abs() <= 0.02,
                "intervalo {d:.3} en {iv:?}"
            );
        }

        // Cada pulso cae justo antes del bombo (adelanto de 40 ms más el retardo de detección).
        for &e in times.iter().filter(|&&t| t >= 5.0) {
            let k = ((e - offset as f64) / period as f64).round() * period as f64 + offset as f64;
            let err = e - k;
            assert!(
                (-0.08..=0.03).contains(&err),
                "pulso {e:.3} vs bombo {k:.3} ({err:+.3})"
            );
        }
    }

    #[test]
    fn ignora_el_bajo_a_contratiempo_y_los_bombos_perdidos() {
        let period = 60.0 / 128.0;
        let audio = render(14.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let k = if n % 7 == 6 { 0.0 } else { kick(since, 0.8) }; // falta 1 de cada 7
            let off = kick(since - period / 2.0, 0.35); // nota de bajo a contratiempo
            k + off + pad(t)
        });
        let (times, tracker) = beats(&audio);

        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 128.0).abs() < 3.0, "bpm = {bpm}");
        for d in intervals_after(&times, 6.0) {
            assert!((d - period as f64).abs() <= 0.025, "intervalo {d:.3}");
        }
    }

    #[test]
    fn no_se_engancha_a_medio_tempo_ni_a_dos_tercios() {
        // 147 bpm con acentos fuerte/flojo y un golpe de bajo cada 3 tiempos: trampas
        // típicas para caer en 73,5 bpm (medio tempo) o 98 bpm (2/3).
        let period = 60.0 / 147.0;
        let audio = render(14.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let amp = if n % 2 == 0 { 0.8 } else { 0.45 };
            let accent = if n % 3 == 0 {
                kick(since - 0.02, 0.3)
            } else {
                0.0
            };
            kick(since, amp) + accent + pad(t)
        });
        let (times, tracker) = beats(&audio);
        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 147.0).abs() < 3.0, "bpm = {bpm}");
        for d in intervals_after(&times, 6.0) {
            assert!((d - period as f64).abs() <= 0.025, "intervalo {d:.3}");
        }
    }

    /// Caja: ráfaga de ruido que decae en 60 ms (ruido determinista).
    fn snare(since: f32, t: f32, amp: f32) -> f32 {
        if !(0.0..0.06).contains(&since) {
            return 0.0;
        }
        let n = ((t * RATE) as u32).wrapping_mul(2_654_435_761) >> 8;
        let noise = (n % 2001) as f32 / 1000.0 - 1.0;
        noise * (1.0 - since / 0.06) * amp
    }

    #[test]
    fn sigue_un_patron_de_rock_bombo_y_caja() {
        // Bombo en 1 y 3, caja en 2 y 4, a 100 bpm: el pulso es cada tiempo.
        let period = 0.6_f32;
        let audio = render(14.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let hit = if n % 2 == 0 {
                kick(since, 0.8)
            } else {
                snare(since, t, 0.5)
            };
            hit + pad(t)
        });
        let (times, tracker) = beats(&audio);
        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 100.0).abs() < 3.0, "bpm = {bpm}");
        for d in intervals_after(&times, 6.0) {
            assert!((d - period as f64).abs() <= 0.025, "intervalo {d:.3}");
        }
    }

    #[test]
    fn distingue_bombo_y_caja() {
        assert_kicks_on_even_beats(0.0);
    }

    #[test]
    fn distingue_bombo_y_caja_con_bajo_en_cada_tiempo() {
        assert_kicks_on_even_beats(0.4);
    }

    /// Bombo en los tiempos pares, caja en los impares, a 100 bpm, más una nota
    /// de bajo de volumen `bass` en todos los tiempos.
    fn assert_kicks_on_even_beats(bass: f32) {
        let period = 0.6_f32;
        let audio = render(14.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let hit = if n % 2 == 0 {
                kick(since, 0.8)
            } else {
                snare(since, t, 0.5)
            };
            let note = (TAU * 110.0 * t).sin() * bass * (-since * 4.0).exp();
            hit + note + pad(t)
        });
        let mut tracker = BeatTracker::new(RATE, 2, Default::default());
        let got: Vec<(f64, bool)> = audio
            .chunks(CHUNK)
            .enumerate()
            .filter_map(|(i, c)| {
                let b = tracker.push(c.iter().copied())?;
                Some((i as f64 * BLOCK_SECS, b.kick))
            })
            .filter(|&(t, _)| t >= 6.0)
            .collect();
        assert!(got.len() >= 8, "pocos pulsos: {}", got.len());
        let mut right = 0;
        for &(t, kick) in &got {
            // El pulso sale un poco antes (offset): se redondea al tiempo más cercano.
            let n = (t / period as f64).round() as i64;
            if kick == (n % 2 == 0) {
                right += 1;
            }
        }
        assert!(
            right * 10 >= got.len() * 9,
            "{right}/{} bien: {got:?}",
            got.len()
        );
    }

    #[test]
    fn se_adapta_a_un_cambio_de_tempo() {
        let (p1, p2) = (0.6_f32, 60.0 / 140.0);
        let audio = render(16.0, |t| {
            let since = if t < 6.0 { t % p1 } else { (t - 6.0) % p2 };
            kick(since, 0.8) + pad(t)
        });
        let (times, _) = beats(&audio);
        let iv = intervals_after(&times, 12.0);
        assert!(iv.len() >= 6);
        for d in iv {
            assert!((d - p2 as f64).abs() <= 0.025, "intervalo {d:.3}");
        }
    }

    #[test]
    fn el_silencio_no_da_pulsos() {
        let (times, _) = beats(&vec![0.0; (RATE * 6.0) as usize * 2]);
        assert!(times.is_empty());
    }

    #[test]
    fn un_tono_constante_no_da_pulsos() {
        let (times, _) = beats(&render(8.0, |t| (TAU * 80.0 * t).sin() * 0.5));
        assert!(times.is_empty(), "pulsos: {times:?}");
    }
}
