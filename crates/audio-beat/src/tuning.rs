use serde::{Deserialize, Serialize};

/// Ajustes del seguidor de tempo que se pueden cambiar en caliente.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tuning {
    /// Desfase del golpe en ms: positivo lo adelanta, negativo lo retrasa.
    pub offset_ms: f32,
    /// Confianza mínima (0–1) para fiarse del tempo. Más baja = arranca antes, se equivoca más.
    pub min_confidence: f32,
    pub min_bpm: f32,
    pub max_bpm: f32,
    /// Tempo preferido cuando hay dudas entre el doble y la mitad.
    pub preferred_bpm: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            offset_ms: 40.0,
            min_confidence: 0.2,
            min_bpm: 70.0,
            max_bpm: 180.0,
            preferred_bpm: 120.0,
        }
    }
}

impl Tuning {
    /// Corrige valores fuera de rango.
    pub fn sanitized(mut self) -> Self {
        self.offset_ms = self.offset_ms.clamp(-300.0, 300.0);
        self.min_confidence = self.min_confidence.clamp(0.05, 0.9);
        self.min_bpm = self.min_bpm.clamp(40.0, 200.0);
        self.max_bpm = self.max_bpm.clamp(self.min_bpm + 20.0, 260.0);
        self.preferred_bpm = self.preferred_bpm.clamp(self.min_bpm, self.max_bpm);
        self
    }
}

/// Un golpe del pulso.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Beat {
    /// Confianza del tempo actual, 0–1.
    pub confidence: f32,
    pub bpm: f32,
    /// El pulso cae en un golpe de bombo (graves) y no de caja o platillos.
    pub kick: bool,
}
