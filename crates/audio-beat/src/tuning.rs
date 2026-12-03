use serde::{Deserialize, Serialize};

/// Ajustes del seguidor de tempo que se pueden cambiar en caliente.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tuning {
    /// Desfase del golpe en ms: positivo lo adelanta, negativo lo retrasa.
    pub offset_ms: f32,
    /// Confianza mínima (0–1) para fiarse del tempo. Más baja = arranca antes, se equivoca más.
    pub min_confidence: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            offset_ms: 40.0,
            min_confidence: 0.2,
        }
    }
}

impl Tuning {
    /// Corrige valores fuera de rango.
    pub fn sanitized(mut self) -> Self {
        self.offset_ms = self.offset_ms.clamp(-300.0, 300.0);
        self.min_confidence = self.min_confidence.clamp(0.05, 0.9);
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
    /// Tiempo dentro del compás de 4 (0 = el 1, el de más graves). Aproximado.
    pub bar_beat: u8,
}
