//! `audio-beat`: escucha lo que suena por la salida de audio por defecto
//! (captura "loopback" de WASAPI, sin micrófono) y avisa en cada golpe de ritmo.
//!
//! No depende de ninguna UI. La captura solo corre mientras está activa
//! ([`BeatHandle::set_active`]), así que en reposo no gasta CPU.
//!
//! ```ignore
//! let beat = audio_beat::spawn(|strength| println!("¡pum! {strength:.2}"));
//! beat.set_active(true);
//! ```

mod onset;
mod tempo;

use std::error::Error;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use tempo::BeatTracker;

/// Cada cuánto el hilo supervisor revisa el estado.
const TICK: Duration = Duration::from_millis(250);
/// Cada cuántos ticks se comprueba si cambió la salida por defecto (auriculares, etc.).
const DEVICE_CHECK_TICKS: u32 = 8;
const RETRY: Duration = Duration::from_secs(3);

type Callback = Arc<Mutex<dyn FnMut(f32) + Send>>;

/// Manejador para encender o apagar la escucha. Barato de clonar.
#[derive(Clone)]
pub struct BeatHandle {
    active: Arc<AtomicBool>,
}

impl BeatHandle {
    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Relaxed);
    }
}

/// Arranca la escucha (apagada al principio). `on_beat` recibe la fuerza del
/// golpe, de 0 a 1, y se llama desde el hilo de audio: debe ser rápido.
pub fn spawn<F>(on_beat: F) -> BeatHandle
where
    F: FnMut(f32) + Send + 'static,
{
    let active = Arc::new(AtomicBool::new(false));
    let callback: Callback = Arc::new(Mutex::new(on_beat));
    let flag = active.clone();
    thread::Builder::new()
        .name("audio-beat".into())
        .spawn(move || supervise(flag, callback))
        .expect("no se pudo crear el hilo audio-beat");
    BeatHandle { active }
}

/// Mantiene abierta la captura y la rehace si falla o cambia la salida de audio.
fn supervise(active: Arc<AtomicBool>, callback: Callback) {
    loop {
        let capture = match Capture::open(callback.clone()) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("audio-beat: no se pudo abrir la captura: {e}");
                thread::sleep(RETRY);
                continue;
            }
        };

        let mut running = false;
        let mut ticks = 0u32;
        loop {
            let want = active.load(Ordering::Relaxed);
            if want != running {
                let result = if want {
                    capture.stream.play().map_err(|e| e.to_string())
                } else {
                    capture.stream.pause().map_err(|e| e.to_string())
                };
                if let Err(e) = result {
                    eprintln!("audio-beat: {e}");
                    break;
                }
                running = want;
            }

            if capture.failed.load(Ordering::Relaxed) {
                break;
            }
            ticks += 1;
            if ticks.is_multiple_of(DEVICE_CHECK_TICKS) &&default_output_name() != capture.device_name {
                break;
            }
            thread::sleep(TICK);
        }
        // Al salir del bucle se suelta `capture` y se vuelve a abrir.
    }
}

struct Capture {
    stream: cpal::Stream,
    failed: Arc<AtomicBool>,
    device_name: Option<String>,
}

impl Capture {
    fn open(callback: Callback) -> Result<Self, Box<dyn Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no hay salida de audio")?;
        let device_name = device.name().ok();
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let failed = Arc::new(AtomicBool::new(false));

        // En WASAPI, abrir una entrada sobre un dispositivo de *salida* es una captura loopback.
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, &config, callback, failed.clone())?,
            SampleFormat::I16 => build::<i16>(&device, &config, callback, failed.clone())?,
            SampleFormat::U16 => build::<u16>(&device, &config, callback, failed.clone())?,
            other => return Err(format!("formato de audio no soportado: {other:?}").into()),
        };

        Ok(Self { stream, failed, device_name })
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    callback: Callback,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let mut tracker = BeatTracker::new(config.sample_rate.0 as f32, config.channels as usize);
    device.build_input_stream(
        config,
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let samples = data.iter().map(|s| f32::from_sample_(*s));
            if let Some(strength) = tracker.push(samples) {
                if let Ok(mut f) = callback.lock() {
                    f(strength);
                }
            }
        },
        move |e| {
            eprintln!("audio-beat: error en la captura: {e}");
            failed.store(true, Ordering::Relaxed);
        },
        None,
    )
}

fn default_output_name() -> Option<String> {
    cpal::default_host().default_output_device()?.name().ok()
}
