//! Aleatorio y repetir de YouTube Music. Chromium no los pasa a GSMTC, así que
//! se leen y se pulsan los botones de la propia página con UI Automation. Solo
//! funciona si YouTube Music es la pestaña visible de su ventana (que puede
//! estar detrás de otras): las pestañas de fondo no tienen árbol accesible.

use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Descendants,
    UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_InvokePatternId,
};

use crate::{automation, is_browser, windows_list};

/// Título de la ventana cuando la pestaña activa es YouTube Music.
const SITE: &str = "youtube music";
/// Palabras de los nombres de los botones (varios idiomas, en minúsculas).
const SHUFFLE: [&str; 6] = [
    "shuffle",
    "aleatori",
    "aléatoire",
    "zufall",
    "casuale",
    "embaralh",
];
const REPEAT: [&str; 6] = [
    "repeat",
    "repetir",
    "repetición",
    "répéter",
    "wiederhol",
    "ripeti",
];
const ONE: [&str; 6] = [" one", " una", " uno", " 1", "un titre", " eins"];
const ALL: [&str; 5] = [" all", " todo", " tout", " alle", " tutt"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageControl {
    Shuffle,
    Repeat,
}

/// Lo que se encontró en la página. Todo vacío si no hay YouTube Music visible.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageControls {
    /// Hay botón de aleatorio (en YouTube Music mezcla la cola; no tiene estado).
    pub shuffle: bool,
    /// Modo de repetición: "none", "track" o "list". `None` = no hay botón.
    pub repeat: Option<&'static str>,
}

/// Lee los botones. Bloqueante.
pub fn page_controls() -> PageControls {
    let mut out = PageControls::default();
    let Some(uia) = automation() else { return out };
    for (_, name) in buttons(&uia) {
        if SHUFFLE.iter().any(|k| name.contains(k)) {
            out.shuffle = true;
        } else if REPEAT.iter().any(|k| name.contains(k)) {
            out.repeat = Some(if ONE.iter().any(|k| name.contains(k)) {
                "track"
            } else if ALL.iter().any(|k| name.contains(k)) {
                "list"
            } else {
                "none"
            });
        }
    }
    out
}

/// Pulsa el botón. `false` si no lo encontró. Bloqueante.
pub fn press_page_control(control: PageControl) -> bool {
    let Some(uia) = automation() else {
        return false;
    };
    let keys: &[&str] = match control {
        PageControl::Shuffle => &SHUFFLE,
        PageControl::Repeat => &REPEAT,
    };
    // El último de la página es el de la barra del reproductor.
    let Some((el, _)) = buttons(&uia)
        .into_iter()
        .rev()
        .find(|(_, n)| keys.iter().any(|k| n.contains(k)))
    else {
        return false;
    };
    unsafe {
        match el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            Ok(p) => match p.Invoke() {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("app-focus: no se pudo pulsar {control:?}: {e}");
                    false
                }
            },
            Err(_) => false,
        }
    }
}

/// Botones de las ventanas de navegador con YouTube Music, con su nombre y su
/// ayuda (el `title` del HTML) en minúsculas.
fn buttons(uia: &IUIAutomation) -> Vec<(IUIAutomationElement, String)> {
    let mut out = Vec::new();
    let wins = windows_list();
    unsafe {
        let Ok(cond) = uia.CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_ButtonControlTypeId.0),
        ) else {
            return out;
        };
        for w in wins
            .iter()
            .filter(|w| is_browser(w) && w.title.to_lowercase().contains(SITE))
        {
            let Ok(root) = uia.ElementFromHandle(w.hwnd) else {
                continue;
            };
            let Ok(all) = root.FindAll(TreeScope_Descendants, &cond) else {
                continue;
            };
            for i in 0..all.Length().unwrap_or(0) {
                let Ok(el) = all.GetElement(i) else { continue };
                let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
                let help = el
                    .CurrentHelpText()
                    .map(|b| b.to_string())
                    .unwrap_or_default();
                out.push((el, format!(" {name} {help}").to_lowercase()));
            }
            if !out.is_empty() {
                break;
            }
        }
    }
    out
}
