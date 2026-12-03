//! Trae al frente la app donde suena la música y, si es un navegador, la
//! pestaña de esa canción (UI Automation sobre la barra de pestañas).
//!
//! `focus` es bloqueante e inicializa COM en el hilo que la llama: usarla en un
//! hilo propio, nunca en el de la UI.

mod page;

pub use page::{page_controls, press_page_control, PageControl, PageControls};

use std::path::Path;

use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern,
    IUIAutomationSelectionItemPattern, IUIAutomationTreeWalker, UIA_DocumentControlTypeId,
    UIA_InvokePatternId, UIA_SelectionItemPatternId, UIA_TabItemControlTypeId, UIA_CONTROLTYPE_ID,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, SW_RESTORE,
    WS_EX_TOOLWINDOW,
};

/// Profundidad máxima al buscar pestañas en el árbol de UI Automation.
const MAX_DEPTH: u32 = 14;

struct Win {
    hwnd: HWND,
    title: String,
    class: String,
    exe: String, // nombre del ejecutable en minúsculas, sin ".exe"
}

/// Trae al frente la ventana de `source` (AppUserModelId de GSMTC) o la que
/// muestre `title`. Devuelve `false` si no encontró ninguna.
pub fn focus(source: Option<&str>, title: &str) -> bool {
    let title = title.trim().to_lowercase();
    let stem = source.map(source_stem).unwrap_or_default();
    let wins = windows_list();

    // 1) Ventana cuyo título ya muestra la canción (Spotify, pestaña activa del navegador).
    if !title.is_empty() {
        if let Some(w) = wins
            .iter()
            .find(|w| w.title.to_lowercase().contains(&title))
        {
            return bring(w.hwnd);
        }
    }

    // 2) Pestaña de un navegador con ese título.
    if !title.is_empty() {
        if let Some(hwnd) = select_tab(&wins, &title, &stem) {
            return bring(hwnd);
        }
    }

    // 3) Cualquier ventana de la app (por el nombre del ejecutable).
    if !stem.is_empty() {
        if let Some(w) = wins.iter().find(|w| w.exe == stem) {
            return bring(w.hwnd);
        }
    }
    false
}

/// "Spotify.exe" → "spotify"; "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic" → "microsoft.zunemusic".
fn source_stem(source: &str) -> String {
    let s = source.rsplit(['\\', '/']).next().unwrap_or(source);
    let s = s.split('!').next().unwrap_or(s);
    let s = s.split('_').next().unwrap_or(s);
    s.trim_end_matches(".exe")
        .trim_end_matches(".EXE")
        .to_lowercase()
}

fn is_browser(w: &Win) -> bool {
    w.class == "Chrome_WidgetWin_1" || w.class == "MozillaWindowClass"
}

fn windows_list() -> Vec<Win> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = &mut *(lparam.0 as *mut Vec<HWND>);
        out.push(hwnd);
        BOOL(1)
    }
    let mut hwnds: Vec<HWND> = Vec::new();
    unsafe {
        if let Err(e) = EnumWindows(Some(collect), LPARAM(&mut hwnds as *mut _ as isize)) {
            eprintln!("app-focus: EnumWindows: {e}");
        }
    }
    let me = unsafe { GetCurrentProcessId() };
    hwnds
        .into_iter()
        .filter_map(|hwnd| unsafe {
            if !IsWindowVisible(hwnd).as_bool() {
                return None;
            }
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            if ex & WS_EX_TOOLWINDOW.0 != 0 {
                return None;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == me {
                return None;
            }
            let title = text(|b| GetWindowTextW(hwnd, b));
            if title.is_empty() {
                return None;
            }
            Some(Win {
                hwnd,
                title,
                class: text(|b| GetClassNameW(hwnd, b)),
                exe: exe_stem(pid),
            })
        })
        .collect()
}

fn text(f: impl FnOnce(&mut [u16]) -> i32) -> String {
    let mut buf = [0u16; 512];
    let n = f(&mut buf).max(0) as usize;
    String::from_utf16_lossy(&buf[..n.min(buf.len())])
}

fn exe_stem(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        if ok.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    }
}

/// Busca en los navegadores una pestaña cuyo nombre contenga `title` y la selecciona.
/// Mira primero los del ejecutable `stem` (p. ej. "opera").
fn select_tab(wins: &[Win], title: &str, stem: &str) -> Option<HWND> {
    let mut browsers: Vec<&Win> = wins.iter().filter(|w| is_browser(w)).collect();
    if browsers.is_empty() {
        return None;
    }
    browsers.sort_by_key(|w| w.exe != stem);

    let uia = automation()?;
    unsafe {
        let walker = uia.ControlViewWalker().ok()?;
        for w in browsers {
            let Ok(root) = uia.ElementFromHandle(w.hwnd) else {
                continue;
            };
            if let Some(tab) = find_tab(&walker, &root, title, 0) {
                activate(&tab);
                return Some(w.hwnd);
            }
        }
    }
    None
}

/// Inicializa COM en el hilo y crea el cliente de UI Automation.
fn automation() -> Option<IUIAutomation> {
    unsafe {
        // Puede fallar si el hilo ya tenía COM en otro modo; aun así se puede seguir.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        match CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) {
            Ok(u) => Some(u),
            Err(e) => {
                eprintln!("app-focus: UI Automation no disponible: {e}");
                None
            }
        }
    }
}

/// Recorre el árbol sin entrar en el contenido de las páginas (`Document`),
/// que es enorme y no tiene pestañas.
unsafe fn find_tab(
    walker: &IUIAutomationTreeWalker,
    el: &IUIAutomationElement,
    title: &str,
    depth: u32,
) -> Option<IUIAutomationElement> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut child = walker.GetFirstChildElement(el).ok();
    while let Some(c) = child {
        let kind = c.CurrentControlType().unwrap_or(UIA_CONTROLTYPE_ID(0));
        if kind == UIA_TabItemControlTypeId {
            let name = c.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            if name.to_lowercase().contains(title) {
                return Some(c);
            }
        } else if kind != UIA_DocumentControlTypeId {
            if let Some(found) = find_tab(walker, &c, title, depth + 1) {
                return Some(found);
            }
        }
        child = walker.GetNextSiblingElement(&c).ok();
    }
    None
}

unsafe fn activate(tab: &IUIAutomationElement) {
    if let Ok(p) =
        tab.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
    {
        if p.Select().is_ok() {
            return;
        }
    }
    if let Ok(p) = tab.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
        if let Err(e) = p.Invoke() {
            eprintln!("app-focus: no se pudo activar la pestaña: {e}");
        }
    }
}

/// Restaura si está minimizada y la pone delante.
fn bring(hwnd: HWND) -> bool {
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }
        if SetForegroundWindow(hwnd).as_bool() {
            return true;
        }
        // Windows solo deja cambiar el primer plano a quien recibió la última
        // entrada; una pulsación de Alt sintética lo desbloquea.
        let key = |flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_MENU,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let inputs = [key(Default::default()), key(KEYEVENTF_KEYUP)];
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        SetForegroundWindow(hwnd).as_bool()
    }
}
