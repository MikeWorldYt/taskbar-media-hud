//! Graba el audio del sistema (loopback) a un archivo crudo para analizar el
//! detector sin conexión: muestras f32 intercaladas, little-endian.
//!
//! `cargo run -p audio-beat --example record -- <archivo.f32> [segundos]`
//! Imprime la frecuencia y los canales, que hacen falta para leerlo.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("falta la ruta del archivo");
    let seconds: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(30);

    let device = cpal::default_host()
        .default_output_device()
        .expect("no hay salida de audio");
    let supported = device.default_output_config().expect("sin configuración");
    let config: cpal::StreamConfig = supported.clone().into();
    assert_eq!(
        supported.sample_format(),
        cpal::SampleFormat::F32,
        "solo se graba en f32"
    );
    println!("rate={} channels={}", config.sample_rate.0, config.channels);

    let buf = Arc::new(Mutex::new(Vec::<f32>::new()));
    let sink = buf.clone();
    let stream = device
        .build_input_stream(
            &config,
            move |data: &[f32], _: &cpal::InputCallbackInfo| {
                sink.lock().unwrap().extend_from_slice(data);
            },
            |e| eprintln!("error: {e}"),
            None,
        )
        .expect("no se pudo abrir la captura");
    stream.play().expect("no se pudo arrancar");
    std::thread::sleep(Duration::from_secs(seconds));
    drop(stream);

    let data = buf.lock().unwrap();
    let mut file = std::fs::File::create(&path).expect("no se pudo crear el archivo");
    for s in data.iter() {
        file.write_all(&s.to_le_bytes()).unwrap();
    }
    println!("{} muestras en {path}", data.len());
}
