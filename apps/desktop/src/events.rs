//! Nombres de los eventos que el backend emite a la UI.
//! Mantener en sincronía con `ui/js/api.js` y con `spec/spec.md`.

/// Payload: `media_core::MediaState`.
pub const MEDIA_STATE: &str = "media-state";

/// Payload: `bool`. `true` = el panel debe bajar, `false` = debe subir.
pub const PANEL: &str = "panel";
