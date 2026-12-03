//! Nombres de los eventos que el backend emite a la UI.
//! Mantener en sincronía con `ui/js/api.js` y con `spec/spec.md`.

/// Payload: `media_core::MediaState`.
pub const MEDIA_STATE: &str = "media-state";

/// Payload: `bool`. `true` = el panel debe bajar, `false` = debe subir.
pub const PANEL: &str = "panel";

/// Payload: `audio_beat::Beat` (`{ confidence, bpm, kick, barBeat }`). Solo se emite con el
/// panel abierto o la ventana de ajustes visible.
pub const BEAT: &str = "beat";

/// Payload: `settings::Settings`. Se emite a todas las ventanas al cambiar los ajustes.
pub const SETTINGS_CHANGED: &str = "settings-changed";
