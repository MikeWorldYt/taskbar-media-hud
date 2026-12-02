use tauri::{
    AppHandle, Manager, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::beat::BeatGate;

pub const MAIN: &str = "main";
pub const SETTINGS: &str = "settings";

pub fn main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(MAIN)
        .ok_or(tauri::Error::WindowNotFound)
}

/// Muestra (y enfoca) la ventana de ajustes. Se crea la primera vez; al
/// cerrarla solo se oculta, para no volver a cargar la página.
pub fn show_settings(app: &AppHandle) -> tauri::Result<()> {
    let win = match app.get_webview_window(SETTINGS) {
        Some(win) => win,
        None => create_settings(app)?,
    };
    win.show()?;
    win.unminimize()?;
    win.set_focus()?;
    app.state::<BeatGate>().set_settings_visible(true);
    Ok(())
}

fn create_settings(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let win = WebviewWindowBuilder::new(app, SETTINGS, WebviewUrl::App("settings.html".into()))
        .title("Settings — Taskbar Media HUD")
        .inner_size(380.0, 500.0)
        .resizable(false)
        .maximizable(false)
        .theme(Some(Theme::Dark))
        .center()
        .visible(false)
        .build()?;

    let gate = app.state::<BeatGate>().inner().clone();
    let handle = win.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            if let Err(e) = handle.hide() {
                eprintln!("ajustes: no se pudo ocultar la ventana: {e}");
            }
            gate.set_settings_visible(false);
        }
    });
    Ok(win)
}
