/// Órdenes que acepta el hilo de medios.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    TogglePlayPause,
    Next,
    Previous,
    /// Pasa a la siguiente app con sesión de medios (Spotify -> Chrome -> ...).
    CycleSource,
}
