//! Arranque con Windows: valor en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! En compilaciones de depuración no se toca, para no registrar el ejecutable de `target/`.

use windows::core::{w, PCWSTR};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
};

const KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Taskbar Media HUD");

/// Registra o quita el arranque con Windows. Los errores se registran y se ignoran.
pub fn set(enabled: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    let result = if enabled {
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("autostart: no se sabe la ruta del ejecutable: {e}");
                return;
            }
        };
        let data: Vec<u16> = format!("\"{}\"", exe.display())
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        }
    } else {
        let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME) };
        // Que no exista ya es lo que queríamos.
        if r == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND {
            return;
        }
        r
    };
    if result.is_err() {
        eprintln!("autostart: {result:?}");
    }
}
