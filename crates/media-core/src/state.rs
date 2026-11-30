use serde::Serialize;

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
}
