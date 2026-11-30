//! Icono en la bandeja del sistema: mostrar/ocultar y salir.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::App;

use crate::window;

const TOGGLE: &str = "toggle";
const QUIT: &str = "quit";

pub fn build(app: &App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, TOGGLE, "Mostrar / ocultar", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Salir", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &quit])?;

    let mut tray = TrayIconBuilder::new().tooltip("win-reprod").menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.on_menu_event(|app, event| match event.id.as_ref() {
        TOGGLE => window::toggle_visibility(app),
        QUIT => app.exit(0),
        _ => {}
    })
    .build(app)?;

    Ok(())
}
