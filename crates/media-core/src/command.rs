/// Órdenes que acepta el hilo de medios.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    TogglePlayPause,
    Next,
    Previous,
    /// Pasa a la siguiente app con sesión de medios (Spotify -> Chrome -> ...).
    CycleSource,
    /// Activa o desactiva el modo aleatorio.
    ToggleShuffle,
    /// Pasa al siguiente modo de repetición: no → lista → pista → no.
    CycleRepeat,
    /// Salta a una posición de la pista, en milisegundos desde el inicio.
    Seek {
        position_ms: u64,
    },
}
