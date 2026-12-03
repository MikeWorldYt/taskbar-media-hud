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
/// Rango de tempo en el que se busca (fijo: el nivel lo elige la canción).
const MIN_BPM: f64 = 60.0;
const MAX_BPM: f64 = 200.0;
/// Cambio de nivel por la batería (ver `drum_level`): al tempo lento si el actual
/// tiene menos de esta parte de su repetición sin platillos; al rápido si la mitad
/// se repite al menos esta parte de bien.
const DRUM_SLOWER_RATIO: f64 = 0.5;
const DRUM_FASTER_RATIO: f64 = 0.9;
/// Pulso cómodo hacia el que se tira ante la duda, como una persona (~120).
const PREFERRED_BPM: f64 = 120.0;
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
/// Cuánto se corrige la fase en cada estimación cuando la diferencia es pequeña:
/// como una persona, que arregla solo parte del desfase en cada golpe.
const PHASE_GAIN: f64 = 0.3;
/// Peso de una estimación nueva al suavizar el periodo (el tempo se corrige más despacio).
const PERIOD_GAIN: f64 = 0.1;
/// Estimaciones seguidas que deben pedir el mismo salto de fase para aplicarlo.
const SNAP_CONFIRM: u32 = 3;
/// Para pasar al doble o a la mitad del tempo, la otra opción debe ganar
/// durante este tiempo seguido (si no, el gato salta entre tempos).
const OCTAVE_HOLD_SECS: f64 = 3.0;
/// La histéresis anterior solo vale cuando el tempo lleva esto enganchado.
const SETTLE_SECS: f64 = 5.0;
/// Tempo recordado tras perderlo (un corte de batería, un puente): si al volver
/// los golpes encajan con él, se retoma al momento en vez de recalcularlo.
const MEMORY_SECS: f64 = 45.0;
/// Golpes recientes que se miran para retomar el tempo recordado.
const RECALL_WINDOW_SECS: f64 = 2.5;
/// Intervalos seguidos que deben encajar (1 o 2 periodos, ± `RECALL_TOLERANCE`):
/// con uno basta, así el gato golpea ya en el segundo golpe de la batería.
const RECALL_INTERVALS: usize = 1;
const RECALL_TOLERANCE: f64 = 0.1;
/// Tras retomar el tempo, este tiempo no se recalcula (la historia aún tiene el corte).
const RECALL_GRACE_SECS: f64 = 4.0;
/// Sin ningún golpe durante esto, la batería paró: el gato deja de tocar (el
/// tempo queda en la memoria para retomarlo).
const QUIET_STOP_SECS: f64 = 1.5;
/// Pulsos por compás (4/4) y suavizado del peso de graves de cada tiempo.
const BAR: usize = 4;
const BAR_GAIN: f32 = 0.15;

/// Ventana alrededor de cada pulso pasado para medir su golpe (ver `is_kick`).
const KIND_WINDOW_SECS: f64 = 0.06;
/// Diferencia mínima de "parte de graves" entre pulsos pares e impares para
/// decir que unos son de bombo y otros de caja.
const KICK_CONTRAST: f32 = 0.12;
/// Sin contraste, es bombo si los graves son al menos esta parte del golpe.
const KICK_SHARE: f32 = 0.6;

/// Golpe real: el onset sube por encima de esta vez su media (~1 s).
const HIT_FACTOR: f32 = 2.5;
/// Constante de tiempo de esa media, en bloques.
const HIT_AVG_BLOCKS: f32 = 100.0;
/// Entre dos golpes reales pasa al menos esto (un redoble rápido va a ~12/s).
const HIT_GAP_SECS: f64 = 0.06;
/// Un golpe cae "en el pulso" si está a menos de esta fracción del periodo.
const ON_GRID: f64 = 0.1;
/// Si en esta ventana hay al menos `RELOCK_HITS` golpes graves (bombo) y como
/// mucho `RELOCK_ON_GRID` de ellos caen en el pulso, el tempo cambió: se olvida
/// la historia vieja y se reengancha ya. Los de caja no cuentan, para que un
/// redoble no dispare un reenganche.
const RELOCK_SECS: f64 = 2.0;
const RELOCK_HITS: usize = 4;
const RELOCK_ON_GRID: f64 = 0.34;
/// Un golpe es grave (bombo, bajo) si sus graves son al menos esta parte de sus agudos.
const LOW_HIT_SHARE: f32 = 0.3;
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
    /// Salto de fase pedido y cuántas estimaciones seguidas lo piden.
    pending_snap: Option<(f64, u32)>,
    /// Periodo alternativo (doble o mitad) y cuántas estimaciones seguidas lo eligen.
    pending_octave: Option<(f64, u32)>,
    /// Estimaciones hechas con este reloj.
    age: u32,
}

pub struct BeatTracker {
    onsets: OnsetEnvelope,
    scratch: Vec<Onset>,
    history: VecDeque<f32>,
    /// Graves y medios-agudos de cada bloque, en paralelo a `history`.
    bands: VecDeque<(f32, f32)>,
    /// Onset sin platillos de cada bloque, en paralelo a `history`.
    body: VecDeque<f32>,
    window: usize,
    /// Bloques procesados en total.
    block: u64,
    since_estimate: u32,
    /// Bloques seguidos sin una estimación fiable.
    unsure_blocks: u32,
    clock: Option<Clock>,
    /// Media del onset para detectar golpes reales.
    hit_avg: f32,
    prev_onset: f32,
    last_hit: f64,
    /// Golpes reales recientes: (instante, cayó en el pulso).
    hits: VecDeque<(f64, bool)>,
    /// La próxima estimación acepta un salto de fase sin confirmarlo.
    relock: bool,
    /// Golpes fuertes recientes (instantes), haya reloj o no.
    recent: VecDeque<f64>,
    /// Último tempo asentado: (periodo, confianza, válido hasta).
    memory: Option<(f64, f64, f64)>,
    /// Hasta cuándo no se recalcula el tempo tras retomarlo de la memoria.
    grace_until: f64,
    /// Pulsos emitidos y peso de graves de cada tiempo del compás (para el 1).
    beats: u64,
    bar_low: [f32; BAR],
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
            body: VecDeque::with_capacity(window),
            window,
            block: 0,
            since_estimate: 0,
            unsure_blocks: 0,
            clock: None,
            hit_avg: 0.0,
            prev_onset: 0.0,
            last_hit: f64::MIN,
            hits: VecDeque::new(),
            relock: false,
            recent: VecDeque::new(),
            memory: None,
            grace_until: f64::MIN,
            beats: 0,
            bar_low: [0.0; BAR],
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
                let bar_beat = self.next_bar_beat();
                beat = Some(Beat {
                    confidence,
                    bpm: bpm as f32,
                    kick: self.is_kick(),
                    bar_beat,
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

    /// Graves del golpe `k` pulsos atrás (máximo en ± `KIND_WINDOW_SECS`), o
    /// `None` si ya no está en la historia.
    fn past_peak(&self, k: f64) -> Option<(f32, f32)> {
        let clock = self.clock.as_ref()?;
        let lead = blocks(self.tuning.offset_ms as f64 / 1000.0);
        let half = blocks(KIND_WINDOW_SECS);
        let last = self.bands.len() as f64 - 1.0;
        let center = last + lead - k * clock.period;
        if center - half < 0.0 {
            return None;
        }
        let (from, to) = ((center - half) as usize, (center + half).min(last) as usize);
        Some(
            self.bands
                .range(from..=to)
                .fold((0.0f32, 0.0f32), |(l, h), &(bl, bh)| (l.max(bl), h.max(bh))),
        )
    }

    /// Cuenta el pulso que sale y devuelve su tiempo dentro del compás (0 = el 1).
    /// El 1 es el tiempo cuyo golpe trae, de media, más graves: se mide el pulso
    /// anterior (ya sonó entero) y se suma a su tiempo del compás.
    fn next_bar_beat(&mut self) -> u8 {
        if self.beats > 0 {
            if let Some((low, _)) = self.past_peak(1.0) {
                let slot = ((self.beats - 1) % BAR as u64) as usize;
                self.bar_low[slot] += BAR_GAIN * (low - self.bar_low[slot]);
            }
        }
        let index = (self.beats % BAR as u64) as usize;
        self.beats += 1;
        let one = (0..BAR)
            .max_by(|&a, &b| self.bar_low[a].total_cmp(&self.bar_low[b]))
            .unwrap_or(0);
        ((index + BAR - one) % BAR) as u8
    }

    /// Si el pulso que acaba de salir es de bombo. No se puede mirar el golpe
    /// actual (el pulso sale antes de que llegue), así que se comparan los
    /// pulsos pasados: los pares (2, 4, 6 atrás, que caen como este) contra los
    /// impares. Así un bajo constante, que sube los graves en todos, no cuenta.
    fn is_kick(&self) -> bool {
        // Parte de graves (0–1) del golpe `k` pulsos atrás.
        let share = |k: f64| -> Option<f32> {
            let (low, high) = self.past_peak(k)?;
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

    /// Mira si este bloque es un golpe real, para reengancharse rápido si los
    /// golpes graves dejan de caer en el pulso (cambio brusco de tempo). Los
    /// golpes sueltos (redobles, adornos) no mueven al gato: como una persona,
    /// sigue el pulso.
    fn detect_hit(&mut self, onset: Onset) {
        let total = onset.total;
        let now = self.now();
        let threshold = HIT_FACTOR * self.hit_avg;
        let rising = total > threshold && self.prev_onset <= threshold;
        self.prev_onset = total;
        self.hit_avg += (total - self.hit_avg) / HIT_AVG_BLOCKS;
        if !rising || self.hit_avg <= 0.0 || now - self.last_hit < blocks(HIT_GAP_SECS) {
            return;
        }
        self.last_hit = now;
        while self
            .recent
            .front()
            .is_some_and(|&t| now - t > blocks(RECALL_WINDOW_SECS))
        {
            self.recent.pop_front();
        }
        self.recent.push_back(now);

        let Some(clock) = self.clock.as_ref() else {
            // Sin reloj (tras un corte): ¿vuelven los golpes al tempo de antes?
            self.recall();
            return;
        };
        // Distancia al pulso más cercano, como fracción del periodo.
        let mut diff = (now - clock.next) / clock.period;
        diff -= diff.round();
        let on_grid = diff.abs() <= ON_GRID;

        while self
            .hits
            .front()
            .is_some_and(|&(t, _)| now - t > blocks(RELOCK_SECS))
        {
            self.hits.pop_front();
        }
        // Un bombo también tiene ataque agudo (el "clic"); una caja casi no tiene graves.
        let low_hit = onset.low >= LOW_HIT_SHARE * onset.high;
        if low_hit {
            self.hits.push_back((now, on_grid));
        }
        let on = self.hits.iter().filter(|&&(_, g)| g).count();
        if self.hits.len() >= RELOCK_HITS && on as f64 <= RELOCK_ON_GRID * self.hits.len() as f64 {
            self.hits.clear();
            // Mismo tempo que antes, solo desfasado (volvió la batería): se retoma ya.
            if self.recall() {
                return;
            }
            let keep = blocks(MIN_HISTORY_SECS) as usize;
            while self.history.len() > keep {
                self.history.pop_front();
                self.bands.pop_front();
                self.body.pop_front();
            }
            self.relock = true;
            self.since_estimate = u32::MAX / 2; // estimar en este mismo bloque
        }
    }

    /// Si los últimos golpes van al tempo recordado, pone el reloj en ese tempo y
    /// en la fase de esos golpes, y el golpe actual cuenta como pulso. Devuelve si lo hizo.
    fn recall(&mut self) -> bool {
        let now = self.now();
        let Some((period, confidence, until)) = self.memory else {
            return false;
        };
        if now > until || self.recent.len() < RECALL_INTERVALS + 1 {
            return false;
        }
        let last: Vec<f64> = self
            .recent
            .iter()
            .rev()
            .take(RECALL_INTERVALS + 1)
            .copied()
            .collect();
        let fits = last.windows(2).all(|w| {
            let k = (w[0] - w[1]) / period;
            let n = k.round();
            (1.0..=2.0).contains(&n) && (k - n).abs() <= RECALL_TOLERANCE
        });
        if !fits {
            return false;
        }
        // El golpe que acaba de sonar es un pulso: se emite ya (`tick` lo ve vencido).
        self.clock = Some(Clock {
            period,
            next: last[0],
            confidence,
            last_emit: f64::MIN,
            pending_snap: None,
            pending_octave: None,
            age: (SETTLE_SECS / REESTIMATE_SECS) as u32,
        });
        self.unsure_blocks = 0;
        self.relock = false;
        self.hits.clear();
        self.grace_until = now + blocks(RECALL_GRACE_SECS);
        true
    }

    fn on_block(&mut self, onset: Onset) -> Option<f32> {
        if self.history.len() == self.window {
            self.history.pop_front();
            self.bands.pop_front();
            self.body.pop_front();
        }
        self.history.push_back(onset.total);
        self.bands.push_back((onset.low, onset.high));
        self.body.push_back(onset.body);
        self.block += 1;
        self.since_estimate += 1;
        self.detect_hit(onset);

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
        if self.clock.is_some() && now - self.last_hit > blocks(QUIET_STOP_SECS) {
            self.clock = None;
            self.hits.clear();
            return None;
        }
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
        if self.now() < self.grace_until && self.clock.is_some() {
            return;
        }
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
        let relock = std::mem::take(&mut self.relock);

        match self.clock.as_mut() {
            None => {
                self.clock = Some(Clock {
                    period,
                    next: target,
                    confidence,
                    last_emit: f64::MIN,
                    pending_snap: None,
                    pending_octave: None,
                    age: 0,
                });
            }
            Some(c) => {
                c.age = if relock { 0 } else { c.age.saturating_add(1) };
                // Al principio el tempo aún se está asentando: puede cambiar libremente.
                let settled = c.age as f64 * REESTIMATE_SECS >= SETTLE_SECS;
                let ratio = period / c.period;
                let octave = (ratio - 2.0).abs() < 0.2 || (ratio - 0.5).abs() < 0.05;
                let mut target = target;
                if (ratio - 1.0).abs() < 0.04 {
                    c.period += PERIOD_GAIN * (period - c.period);
                    c.pending_octave = None;
                } else if octave && settled && !relock {
                    // Doble o mitad: solo si gana durante `OCTAVE_HOLD_SECS` seguidos.
                    let count = match c.pending_octave {
                        Some((p, n)) if ((p - period) / p).abs() < 0.08 => n + 1,
                        _ => 1,
                    };
                    if count as f64 * REESTIMATE_SECS >= OCTAVE_HOLD_SECS {
                        c.period = period;
                        c.pending_octave = None;
                    } else {
                        c.pending_octave = Some((period, count));
                        // Se sigue con el tempo actual: la fase se mide con su periodo.
                        target = c.next;
                    }
                } else {
                    c.period = period;
                    c.pending_octave = None;
                }
                // Diferencia de fase, llevada a [-P/2, P/2].
                let mut diff = target - c.next;
                diff -= c.period * (diff / c.period).round();
                if diff.abs() <= SNAP_FRACTION * c.period {
                    c.next += PHASE_GAIN * diff;
                    c.pending_snap = None;
                } else {
                    // Un salto grande (cambio de canción) debe repetirse `SNAP_CONFIRM`
                    // veces seguidas: así un bombo perdido o una nota suelta no desfasa
                    // al gato. Tras un cambio de tempo detectado (`relock`) se salta ya.
                    let count = match c.pending_snap {
                        Some((prev, n)) if (prev - diff).abs() <= 0.15 * c.period => n + 1,
                        _ => 1,
                    };
                    if relock || count >= SNAP_CONFIRM {
                        c.next += diff;
                        c.pending_snap = None;
                    } else {
                        c.pending_snap = Some((diff, count));
                    }
                }
                c.confidence = confidence;
                if settled {
                    let until = self.block as f64 + blocks(MEMORY_SECS);
                    self.memory = Some((c.period, c.confidence, until));
                }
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

        let min_lag = blocks(60.0 / MAX_BPM).floor() as usize;
        let max_lag = blocks(60.0 / MIN_BPM).ceil() as usize;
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
            let oct = (bpm / PREFERRED_BPM).log2() / PRIOR_OCTAVES;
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
        let best = self.drum_level(best, min_lag, max_lag, &prior);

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

    /// Elige entre el periodo, su doble y su mitad mirando solo bombo, bajo y
    /// caja (sin platillos): los hi-hats suelen ir al doble y engañan a la
    /// autocorrelación total. Cambia solo si el otro nivel gana con claridad.
    fn drum_level(
        &self,
        best: usize,
        min_lag: usize,
        max_lag: usize,
        prior: &impl Fn(usize) -> f64,
    ) -> usize {
        let n = self.body.len();
        let mean = self.body.iter().map(|&v| v as f64).sum::<f64>() / n.max(1) as f64;
        let x: Vec<f64> = self.body.iter().map(|&v| v as f64 - mean).collect();
        let r0: f64 = x.iter().map(|v| v * v).sum();
        if r0 < 1e-9 {
            return best;
        }
        let acf = |lag: usize| -> f64 {
            // Máximo en ± 1 bloque: el periodo real tiene decimales.
            (lag.saturating_sub(1)..=lag + 1)
                .filter(|&l| l > 0 && l < n)
                .map(|l| {
                    let s: f64 = (l..n).map(|t| x[t] * x[t - l]).sum();
                    s / r0 * n as f64 / (n - l) as f64
                })
                .fold(f64::MIN, f64::max)
        };
        let here = acf(best);
        let slower = best * 2;
        let faster = best / 2;
        // Más lento: el pulso elegido casi no tiene bombo ni caja (son los hi-hats)
        // y su doble sí.
        if slower <= max_lag && here < DRUM_SLOWER_RATIO * acf(slower) {
            return slower;
        }
        // Más rápido: la batería marca igual de bien la mitad y es un pulso más cómodo.
        if faster >= min_lag
            && acf(faster) > DRUM_FASTER_RATIO * here
            && prior(faster) > prior(best)
        {
            return faster;
        }
        best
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
            .filter_map(|(i, c)| {
                t.push(c.iter().copied())?;
                Some(i as f64 * BLOCK_SECS)
            })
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
    fn se_reengancha_rapido_tras_un_cambio_brusco() {
        // 100 bpm y de golpe 140: a los 2,5 s del cambio ya debe ir al nuevo tempo.
        let (p1, p2) = (0.6_f32, 60.0 / 140.0);
        let audio = render(12.0, |t| {
            let since = if t < 6.0 { t % p1 } else { (t - 6.0) % p2 };
            kick(since, 0.8) + pad(t)
        });
        let (times, _) = beats(&audio);
        let iv = intervals_after(&times, 8.5);
        assert!(iv.len() >= 6);
        for d in iv {
            assert!((d - p2 as f64).abs() <= 0.03, "intervalo {d:.3}");
        }
    }

    #[test]
    fn encuentra_el_primer_tiempo_del_compas() {
        // 120 bpm, 4/4: el bombo del 1 es mucho más fuerte que el resto.
        let period = 0.5_f32;
        let audio = render(16.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let amp = if n % 4 == 0 { 0.9 } else { 0.3 };
            kick(since, amp) + pad(t)
        });
        let mut tracker = BeatTracker::new(RATE, 2, Default::default());
        let got: Vec<(f64, u8)> = audio
            .chunks(CHUNK)
            .enumerate()
            .filter_map(|(i, c)| {
                let b = tracker.push(c.iter().copied())?;
                Some((i as f64 * BLOCK_SECS, b.bar_beat))
            })
            .filter(|&(t, _)| t >= 10.0)
            .collect();
        assert!(got.len() >= 8);
        for &(t, bar) in &got {
            let n = (t / period as f64).round() as i64;
            assert_eq!(bar == 0, n % 4 == 0, "t = {t:.2}, tiempo {bar}: {got:?}");
        }
    }

    #[test]
    fn retoma_el_ritmo_tras_un_corte_de_bateria() {
        // 110 bpm, corte de 8 s (solo el fondo) y la batería vuelve al mismo tempo
        // con otra fase: desde el segundo golpe ya debe ir en fase con ella.
        let period = 60.0 / 110.0_f32;
        let back = 18.13_f32;
        let audio = render(24.0, |t| {
            let hit = if t < 10.0 {
                kick(t % period, 0.8)
            } else if t >= back {
                kick((t - back) % period, 0.8)
            } else {
                0.0
            };
            hit + pad(t)
        });
        let (times, _) = beats(&audio);
        // Golpea ya en el segundo golpe de la batería (memoria del tempo).
        let second = (back + period) as f64;
        assert!(
            times.iter().any(|&t| (t - second).abs() <= 0.03),
            "sin golpe en {second:.2}: {times:?}"
        );
        let after: Vec<f64> = times
            .iter()
            .copied()
            .filter(|&t| t >= second - 0.05)
            .collect();
        assert!(after.len() >= 6, "pulsos tras volver: {times:?}");
        // Durante el corte deja de tocar enseguida.
        let quiet: Vec<f64> = times
            .iter()
            .copied()
            .filter(|&t| (12.0..back as f64).contains(&t))
            .collect();
        assert!(quiet.is_empty(), "toca durante el corte: {quiet:?}");
        for t in after {
            // Fase respecto a los golpes nuevos, en fracción del periodo (el pulso sale
            // un poco antes por el offset).
            let x = (t - back as f64) / period as f64;
            let off = (x - x.round()).abs();
            assert!(off <= 0.12, "pulso en {t:.2} desfasado {off:.2}");
        }
    }

    /// Hi-hat: chasquido agudo de 25 ms (ruido derivado, casi sin graves).
    fn hihat(since: f32, t: f32, amp: f32) -> f32 {
        if !(0.0..0.025).contains(&since) {
            return 0.0;
        }
        let noise = |i: u32| (i.wrapping_mul(2_654_435_761) >> 8) % 2001;
        let i = (t * RATE) as u32;
        let d = noise(i) as f32 - noise(i.wrapping_sub(1)) as f32;
        d / 2000.0 * (1.0 - since / 0.025) * amp
    }

    #[test]
    fn sigue_la_bateria_y_no_los_hi_hats_al_doble() {
        // 75 bpm: bombo y caja en los tiempos, hi-hat fuerte en cada corchea (150).
        // La preferencia por ~120 sola elegiría los hi-hats.
        let period = 60.0 / 75.0_f32;
        let audio = render(14.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let drum = if n % 2 == 0 {
                kick(since, 0.8)
            } else {
                snare(since, t, 0.5)
            };
            drum + hihat(t % (period / 2.0), t, 0.9) + pad(t)
        });
        let (_, tracker) = beats(&audio);
        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 75.0).abs() < 3.0, "bpm = {bpm}");
    }

    /// Acorde de piano: tres notas con ataque de 15 ms y caída lenta (0,6 s).
    fn chord(since: f32, t: f32, root: f32, amp: f32) -> f32 {
        if since < 0.0 {
            return 0.0;
        }
        let env = (since / 0.015).min(1.0) * (-since / 0.6).exp();
        [1.0, 1.26, 1.5]
            .iter()
            .map(|r| (TAU * root * r * t).sin())
            .sum::<f32>()
            * env
            * amp
    }

    #[test]
    fn sigue_un_piano_sin_bateria() {
        // 100 bpm, un acorde por tiempo que cambia de nota, sin percusión, con
        // cuerdas sostenidas de fondo.
        let period = 0.6_f32;
        let roots = [220.0, 196.0, 247.0, 175.0];
        let audio = render(16.0, |t| {
            let n = (t / period).floor() as i64;
            let since = t - n as f32 * period;
            let root = roots[(n % 4) as usize];
            let strings = (TAU * 330.0 * t).sin() * 0.08;
            chord(since, t, root, 0.15) + strings + pad(t)
        });
        let (times, tracker) = beats(&audio);
        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 100.0).abs() < 3.0, "bpm = {bpm}");
        let iv = intervals_after(&times, 6.0);
        assert!(iv.len() >= 12, "pocos pulsos: {times:?}");
        for d in iv {
            assert!((d - period as f64).abs() <= 0.03, "intervalo {d:.3}");
        }
    }

    #[test]
    fn sigue_notas_ligadas_con_pedal() {
        // 100 bpm: cada tiempo entra una nota nueva (ataque de 60 ms) y la anterior
        // sigue sonando (pedal): el volumen total casi no sube, cambia la nota.
        let period = 0.6_f32;
        let notes = [262.0, 330.0, 392.0, 294.0, 349.0, 440.0, 247.0, 311.0];
        let audio = render(16.0, |t| {
            let n = (t / period).floor() as i64;
            let mut x = 0.0;
            for back in 0..3 {
                let k = n - back;
                if k < 0 {
                    continue;
                }
                let since = t - k as f32 * period;
                let env = (since / 0.06).min(1.0) * (-since / 1.5).exp();
                x += (TAU * notes[(k % 8) as usize] * t).sin() * env * 0.12;
            }
            x + pad(t)
        });
        let (times, tracker) = beats(&audio);
        let bpm = tracker.bpm().expect("debería tener tempo");
        assert!((bpm - 100.0).abs() < 3.0, "bpm = {bpm}");
        let iv = intervals_after(&times, 6.0);
        assert!(iv.len() >= 12, "pocos pulsos: {times:?}");
    }

    /// Analiza una grabación de `--example record`. No corre por defecto:
    /// `AUDIO_BEAT_FILE=… AUDIO_BEAT_RATE=192000 cargo test -p audio-beat analiza -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn analiza_una_grabacion() {
        let path = std::env::var("AUDIO_BEAT_FILE").expect("AUDIO_BEAT_FILE");
        let rate: f32 = std::env::var("AUDIO_BEAT_RATE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(48_000.0);
        let bytes = std::fs::read(path).expect("no se pudo leer");
        let samples: Vec<f32> = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        let chunk = (rate / 100.0) as usize * 2;
        let mut t = BeatTracker::new(rate, 2, Default::default());
        let mut last = 0.0;
        for (i, c) in samples.chunks(chunk).enumerate() {
            if let Some(b) = t.push(c.iter().copied()) {
                let at = i as f64 * BLOCK_SECS;
                println!(
                    "{at:6.2}s +{:.3} {:6.1} bpm conf {:.2} kick {} bar {}",
                    at - last,
                    b.bpm,
                    b.confidence,
                    b.kick as u8,
                    b.bar_beat
                );
                last = at;
            }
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
