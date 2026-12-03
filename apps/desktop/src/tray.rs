//! Icono en la bandeja del sistema: ajustes, fijar el panel abierto y salir.

use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{App, AppHandle, Manager, Wry};

use crate::settings::Store;
use crate::{commands, window};

const SETTINGS: &str = "settings";
const PIN: &str = "pin";
const QUIT: &str = "quit";

/// La casilla "Keep panel open", para tenerla en sintonía con el ajuste `keepOpen`.
struct PinItem(CheckMenuItem<Wry>);

pub fn build(app: &App, pinned: bool) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, SETTINGS, "Settings…", true, None::<&str>)?;
    let pin = CheckMenuItem::with_id(app, PIN, "Keep panel open", true, pinned, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &pin, &quit])?;
    app.manage(PinItem(pin.clone()));

    let mut tray = TrayIconBuilder::new()
        .tooltip("Taskbar Media HUD")
        .menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.on_menu_event(move |app, event| match event.id.as_ref() {
        SETTINGS => {
            if let Err(e) = window::show_settings(app) {
                eprintln!("bandeja: no se pudo abrir los ajustes: {e}");
            }
        }
        PIN => {
            // Se guarda como ajuste, así la ventana de ajustes también lo refleja.
            let mut s = app.state::<Store>().get();
            s.keep_open = pin.is_checked().unwrap_or(false);
            if let Err(e) = commands::apply_settings(app, s) {
                eprintln!("bandeja: {e}");
            }
        }
        QUIT => app.exit(0),
        _ => {}
    })
    .build(app)?;

    Ok(())
}

/// Marca o desmarca la casilla de la bandeja.
pub fn set_pinned(app: &AppHandle, pinned: bool) {
    if let Some(item) = app.try_state::<PinItem>() {
        if let Err(e) = item.0.set_checked(pinned) {
            eprintln!("bandeja: {e}");
        }
    }
}
