//! Panel escondido que sale desde un borde de la pantalla (arriba, izquierda o
//! derecha, según `Position`).
//!
//! Un hilo mira el cursor cada `TICK`:
//! - Cerrado: si el cursor se queda `DWELL` en la franja del borde, junto al
//!   panel, la ventana se coloca en su sitio y la UI anima la entrada.
//! - Abierto: si el cursor sale del panel durante `LINGER`, la UI anima la
//!   subida y, al terminar, la ventana se saca de la pantalla para que no tape
//!   clics.
//!
//! La ventana nunca se muestra/oculta (eso le robaría el foco a la app en la
//! que escribes): solo se mueve dentro o fuera de la pantalla.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, LogicalSize, PhysicalPosition, WebviewWindow};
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

/// Escondida, la ventana se aparca muy lejos: así no asoma en un monitor vecino.
const PARKED: PhysicalPosition<i32> = PhysicalPosition {
    x: -32000,
    y: -32000,
};

/// Borde de la pantalla del que sale el panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    #[default]
    Top,
    Left,
    Right,
}

impl Position {
    /// Tamaño de la ventana en píxeles lógicos (incluye el margen de la sombra).
    /// Mantener en sincronía con `ui/css/style.css`.
    pub fn window_size(self) -> LogicalSize<f64> {
        match self {
            Position::Top => LogicalSize::new(500.0, 186.0),
            Position::Left | Position::Right => LogicalSize::new(262.0, 470.0),
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            1 => Position::Left,
            2 => Position::Right,
            _ => Position::Top,
        }
    }

    fn as_u8(self) -> u8 {
        match self {
            Position::Top => 0,
            Position::Left => 1,
            Position::Right => 2,
        }
    }
}

/// Estado compartido con la bandeja y los ajustes.
#[derive(Clone, Default)]
pub struct Reveal {
    pinned: Arc<AtomicBool>,
    position: Arc<AtomicU8>,
}

impl Reveal {
    pub fn set_pinned(&self, pinned: bool) {
        self.pinned.store(pinned, Ordering::Relaxed);
    }

    /// El hilo lo recoge en el siguiente tick: cierra el panel, cambia el
    /// tamaño de la ventana y recalcula la geometría.
    pub fn set_position(&self, position: Position) {
        self.position.store(position.as_u8(), Ordering::Relaxed);
    }

    fn position(&self) -> Position {
        Position::from_u8(self.position.load(Ordering::Relaxed))
    }
}

#[derive(Clone, Copy)]
struct Geometry {
    pos: Position,
    /// Esquina superior izquierda de la ventana a la vista.
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// Límites del monitor.
    left: i32,
    top: i32,
    right: i32,
    edge: i32,
    slack: i32,
}

impl Geometry {
    fn read(win: &WebviewWindow, pos: Position) -> Option<Self> {
        let monitor = win.primary_monitor().ok()??;
        let scale = monitor.scale_factor();
        // Se calcula del tamaño lógico: tras `set_size`, `outer_size` tarda en enterarse.
        let size = pos.window_size().to_physical::<i32>(scale);
        let (w, h) = (size.width, size.height);
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let (mw, mh) = (m_size.width as i32, m_size.height as i32);
        let (x, y) = match pos {
            Position::Top => (m_pos.x + (mw - w) / 2, m_pos.y),
            Position::Left => (m_pos.x, m_pos.y + (mh - h) / 2),
            Position::Right => (m_pos.x + mw - w, m_pos.y + (mh - h) / 2),
        };
        Some(Self {
            pos,
            x,
            y,
            w,
            h,
            left: m_pos.x,
            top: m_pos.y,
            right: m_pos.x + mw,
            edge: (EDGE * scale).ceil() as i32,
            slack: (SLACK * scale) as i32,
        })
    }

    fn in_trigger(&self, p: POINT) -> bool {
        let along_x = p.x >= self.x && p.x < self.x + self.w;
        let along_y = p.y >= self.y && p.y < self.y + self.h;
        match self.pos {
            Position::Top => p.y < self.top + self.edge && along_x,
            Position::Left => p.x < self.left + self.edge && along_y,
            Position::Right => p.x >= self.right - self.edge && along_y,
        }
    }

    fn inside_panel(&self, p: POINT) -> bool {
        p.x >= self.x - self.slack
            && p.x < self.x + self.w + self.slack
            && p.y >= self.y - self.slack
            && p.y < self.y + self.h + self.slack
    }

    fn shown(&self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(self.x, self.y)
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
    let mut pos = reveal.position();
    let _ = win.set_size(pos.window_size());
    let Some(mut geo) = Geometry::read(&win, pos) else {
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

        // Cambio de borde en los ajustes: cerrar, redimensionar y recolocar.
        let wanted = reveal.position();
        if wanted != pos {
            pos = wanted;
            if open {
                open = false;
                let _ = win.emit(events::PANEL, false);
                on_toggle(false);
            }
            dwell = Duration::ZERO;
            away = Duration::ZERO;
            let _ = win.set_position(PARKED);
            let _ = win.set_size(pos.window_size());
            if let Some(g) = Geometry::read(&win, pos) {
                geo = g;
            }
            geo_at = Instant::now();
        }

        if !open && geo_at.elapsed() >= GEOMETRY_REFRESH {
            if let Some(g) = Geometry::read(&win, pos) {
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
                let _ = win.set_position(PARKED);
            }
        }
    }
}
