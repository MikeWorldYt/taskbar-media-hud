use serde::Serialize;

/// Modo de repetición de la sesión.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    None,
    Track,
    List,
}

/// Foto del estado de la sesión activa. Se serializa en camelCase porque es el
/// contrato con la UI (ver `spec/spec.md`, sección "Contrato UI ↔ backend").
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    /// AppUserModelId de la fuente, p. ej. "Spotify.exe", "Chrome", "MSEdge".
    pub source: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    /// Carátula como data URL (base64), si la app la expone.
    pub thumbnail: Option<String>,
    /// Cuántas apps tienen una sesión de medios abierta.
    pub session_count: usize,

    /// Posición en ms en el instante `updated_at_ms`. Algunas apps (los
    /// navegadores) solo la actualizan al pausar o saltar: si `playing`, la UI
    /// debe extrapolar `position_ms + (ahora - updated_at_ms)`.
    pub position_ms: u64,
    /// Duración de la pista en ms. 0 = desconocida (p. ej. un directo).
    pub duration_ms: u64,
    /// Momento de la última actualización de la posición, en ms Unix.
    pub updated_at_ms: i64,
    /// La app permite saltar a una posición.
    pub can_seek: bool,
    /// Modo aleatorio. `None` = la app no permite cambiarlo.
    pub shuffle: Option<bool>,
    /// Modo de repetición. `None` = la app no permite cambiarlo.
    pub repeat: Option<Repeat>,
}
