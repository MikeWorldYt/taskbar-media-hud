//! Ajustes del usuario: afinado del ritmo, personaje y borde del panel. Se guardan en
//! `app_config_dir()/settings.json` y se cargan al arrancar.

use std::path::PathBuf;
use std::sync::Mutex;

use audio_beat::Tuning;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::reveal::Position;

const FILE: &str = "settings.json";
pub const DEFAULT_CHARACTER: &str = "bongo-cat";

/// Los campos que faltan toman su valor por defecto: `{}` restablece todo.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub tuning: Tuning,
    /// Clave del registro de `ui/js/characters.js`.
    pub character: String,
    /// Borde de la pantalla del que sale el panel.
    pub position: Position,
    /// Arrancar con Windows (por defecto sí).
    pub launch_at_startup: bool,
    /// Panel siempre abierto (lo mismo que "Keep panel open" en la bandeja).
    pub keep_open: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tuning: Tuning::default(),
            character: DEFAULT_CHARACTER.into(),
            position: Position::default(),
            launch_at_startup: true,
            keep_open: false,
        }
    }
}

impl Settings {
    fn sanitized(self) -> Self {
        let character = self.character.trim();
        Self {
            tuning: self.tuning.sanitized(),
            character: if character.is_empty() {
                DEFAULT_CHARACTER.into()
            } else {
                character.into()
            },
            position: self.position,
            launch_at_startup: self.launch_at_startup,
            keep_open: self.keep_open,
        }
    }
}

/// Ajustes en memoria más la ruta del archivo. Va en el estado de Tauri.
pub struct Store {
    path: Option<PathBuf>,
    current: Mutex<Settings>,
}

impl Store {
    /// Lee el archivo; ante cualquier error usa los valores por defecto.
    pub fn load(app: &AppHandle) -> Self {
        let path = match app.path().app_config_dir() {
            Ok(dir) => Some(dir.join(FILE)),
            Err(e) => {
                eprintln!("ajustes: no hay carpeta de configuración: {e}");
                None
            }
        };
        let current = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| match serde_json::from_str::<Settings>(&text) {
                Ok(s) => Some(s.sanitized()),
                Err(e) => {
                    eprintln!("ajustes: archivo no válido, uso los de fábrica: {e}");
                    None
                }
            })
            .unwrap_or_default();
        Self {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn get(&self) -> Settings {
        self.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Aplica los ajustes (saneados) y devuelve lo que quedó guardado en memoria.
    pub fn set(&self, settings: Settings) -> Settings {
        let settings = settings.sanitized();
        *self.current.lock().unwrap_or_else(|e| e.into_inner()) = settings.clone();
        settings
    }

    /// Escribe los ajustes actuales en disco.
    pub fn save(&self) -> Result<(), String> {
        let path = self
            .path
            .as_ref()
            .ok_or("no hay carpeta de configuración")?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(&self.get()).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }
}
