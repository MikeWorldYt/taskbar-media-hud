//! Icono en la bandeja del sistema: fijar el panel abierto y salir.

use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::App;

use crate::reveal::Reveal;

const PIN: &str = "pin";
const QUIT: &str = "quit";

pub fn build(app: &App, reveal: Reveal) -> tauri::Result<()> {
    let pin = CheckMenuItem::with_id(app, PIN, "Fijar panel abierto", true, false, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Salir", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&pin, &quit])?;

    let mut tray = TrayIconBuilder::new()
        .tooltip("win-reprod — lleva el ratón al borde superior")
        .menu(&menu);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    let pin_item = pin.clone();
    tray.on_menu_event(move |app, event| match event.id.as_ref() {
        PIN => reveal.set_pinned(pin_item.is_checked().unwrap_or(false)),
        QUIT => app.exit(0),
        _ => {}
    })
    .build(app)?;

    Ok(())
}
