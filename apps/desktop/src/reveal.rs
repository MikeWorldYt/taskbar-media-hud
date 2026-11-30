//! Panel escondido que baja desde el borde superior de la pantalla.
//!
//! Un hilo mira el cursor cada `TICK`:
//! - Cerrado: si el cursor se queda `DWELL` en la franja superior, justo encima
//!   del panel, la ventana se coloca arriba y la UI anima la bajada.
//! - Abierto: si el cursor sale del panel durante `LINGER`, la UI anima la
//!   subida y, al terminar, la ventana se saca de la pantalla para que no tape
//!   clics.
//!
//! La ventana nunca se muestra/oculta (eso le robaría el foco a la app en la
//! que escribes): solo se mueve dentro o fuera de la pantalla.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{Emitter, PhysicalPosition, WebviewWindow};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW,
};

use crate::events;

const TICK: Duration = Duration::from_millis(30);
/// Tiempo que hay que dejar el cursor arriba para abrir (evita aperturas al ir a las pestañas).
const DWELL: Duration = Duration::from_millis(150);
/// Tiempo fuera del panel antes de cerrarlo.
const LINGER: Duration = Duration::from_millis(450);
/// Duración de la animación de la UI; tras ella la ventana sale de la pantalla.
const ANIM: Duration = Duration::from_millis(260);
/// Cada cuánto se recalcula la geometría (cambios de resolución).
const GEOMETRY_REFRESH: Duration = Duration::from_secs(3);

/// Alto de la franja activadora, en píxeles lógicos.
const EDGE: f64 = 2.0;
/// Margen alrededor del panel que sigue contando como "dentro", en píxeles lógicos.
const SLACK: f64 = 24.0;

/// Estado compartido con la bandeja.
#[derive(Clone, Default)]
pub struct Reveal {
    pinned: Arc<AtomicBool>,
}

impl Reveal {
    pub fn set_pinned(&self, pinned: bool) {
        self.pinned.store(pinned, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy)]
struct Geometry {
    x: i32,
    top: i32,
    w: i32,
    h: i32,
    edge: i32,
    slack: i32,
}

impl Geometry {
    fn read(win: &WebviewWindow) -> Option<Self> {
        let monitor = win.primary_monitor().ok()??;
        let scale = monitor.scale_factor();
        let size = win.outer_size().ok()?;
        let (w, h) = (size.width as i32, size.height as i32);
        let m_pos = monitor.position();
        let m_size = monitor.size();
        Some(Self {
            x: m_pos.x + (m_size.width as i32 - w) / 2,
            top: m_pos.y,
            w,
            h,
            edge: (EDGE * scale).ceil() as i32,
            slack: (SLACK * scale) as i32,
        })
    }

    fn in_trigger(&self, p: POINT) -> bool {
        p.y < self.top + self.edge && p.x >= self.x && p.x < self.x + self.w
    }

    fn inside_panel(&self, p: POINT) -> bool {
        p.x >= self.x - self.slack
            && p.x < self.x + self.w + self.slack
            && p.y >= self.top
            && p.y < self.top + self.h + self.slack
    }

    fn shown(&self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(self.x, self.top)
    }

    fn hidden(&self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(self.x, self.top - self.h - 50)
    }
}

/// Hace que la ventana no se active al pulsarla ni salga en Alt+Tab.
pub fn make_non_activating(win: &WebviewWindow) {
    let Ok(raw) = win.hwnd() else { return };
    let hwnd = HWND(raw.0 as _);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flags = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | flags);
    }
}

/// `on_toggle` se llama cada vez que el panel se abre (`true`) o se cierra (`false`).
pub fn spawn<F>(win: WebviewWindow, reveal: Reveal, on_toggle: F)
where
    F: Fn(bool) + Send + 'static,
{
    std::thread::Builder::new()
        .name("reveal".into())
        .spawn(move || run(win, reveal, on_toggle))
        .expect("no se pudo crear el hilo reveal");
}

fn cursor() -> Option<POINT> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|_| p)
}

fn mouse_down() -> bool {
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 }
}

fn run(win: WebviewWindow, reveal: Reveal, on_toggle: impl Fn(bool)) {
    let Some(mut geo) = Geometry::read(&win) else {
        eprintln!("reveal: no se pudo leer el monitor");
        return;
    };
    // WebView2 no pinta si la ventana nace fuera de la pantalla: la dejamos un
    // momento en su sitio (el panel está recogido, así que no se ve nada) y
    // luego la sacamos.
    let _ = win.set_position(geo.shown());
    let mut geo_at = Instant::now();

    let mut open = false;
    let mut dwell = Duration::ZERO;
    let mut away = Duration::ZERO;
    let mut park_at: Option<Instant> = Some(Instant::now() + Duration::from_millis(600));

    loop {
        std::thread::sleep(TICK);

        if !open && geo_at.elapsed() >= GEOMETRY_REFRESH {
            if let Some(g) = Geometry::read(&win) {
                geo = g;
            }
            geo_at = Instant::now();
        }

        let pinned = reveal.pinned.load(Ordering::Relaxed);
        let Some(p) = cursor() else { continue };

        if open {
            if pinned || geo.inside_panel(p) {
                away = Duration::ZERO;
            } else {
                away += TICK;
                if away >= LINGER {
                    open = false;
                    away = Duration::ZERO;
                    let _ = win.emit(events::PANEL, false);
                    on_toggle(false);
                    park_at = Some(Instant::now() + ANIM);
                }
            }
        } else {
            // Sin pulsar: así no se abre mientras arrastras una ventana o pestaña.
            if pinned || (geo.in_trigger(p) && !mouse_down()) {
                dwell += TICK;
                if pinned || dwell >= DWELL {
                    open = true;
                    dwell = Duration::ZERO;
                    park_at = None;
                    let _ = win.set_position(geo.shown());
                    let _ = win.emit(events::PANEL, true);
                    on_toggle(true);
                }
            } else {
                dwell = Duration::ZERO;
            }

            if park_at.is_some_and(|t| Instant::now() >= t) {
                park_at = None;
                let _ = win.set_position(geo.hidden());
            }
        }
    }
}
