//! Cuándo escucha `audio-beat`: mientras suena música (aunque el panel esté
//! cerrado, así al abrirlo el gato ya lleva el ritmo), con el panel abierto o con
//! la ventana de ajustes visible. Cada lado avisa por separado y aquí se combinan.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use audio_beat::{BeatHandle, Tuning};

/// Va en el estado de Tauri. Barato de clonar.
#[derive(Clone)]
pub struct BeatGate {
    beat: BeatHandle,
    panel: Arc<AtomicBool>,
    settings: Arc<AtomicBool>,
    playing: Arc<AtomicBool>,
}

impl BeatGate {
    pub fn new(beat: BeatHandle) -> Self {
        Self {
            beat,
            panel: Arc::default(),
            settings: Arc::default(),
            playing: Arc::default(),
        }
    }

    pub fn set_panel_open(&self, open: bool) {
        self.panel.store(open, Ordering::Relaxed);
        self.apply();
    }

    pub fn set_settings_visible(&self, visible: bool) {
        self.settings.store(visible, Ordering::Relaxed);
        self.apply();
    }

    /// La sesión de medios activa está sonando.
    pub fn set_playing(&self, playing: bool) {
        if self.playing.swap(playing, Ordering::Relaxed) != playing {
            self.apply();
        }
    }

    pub fn set_tuning(&self, tuning: Tuning) {
        self.beat.set_tuning(tuning);
    }

    fn apply(&self) {
        let active = self.playing.load(Ordering::Relaxed)
            || self.panel.load(Ordering::Relaxed)
            || self.settings.load(Ordering::Relaxed);
        self.beat.set_active(active);
    }
}
