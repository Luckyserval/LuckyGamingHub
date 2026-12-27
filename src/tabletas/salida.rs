//! Lleva el lápiz a Windows: como lápiz con presión (Windows Ink) o como puntero de mouse.

use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PCWSTR};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pantalla {
    /// Como `\\.\DISPLAY1`.
    pub nombre: String,
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
    pub principal: bool,
    /// Ancho y alto en milímetros, según el monitor.
    pub mm: (i32, i32),
}

/// Píxeles verdaderos aunque Windows agrande la imagen: el proceso de fondo no tiene ventana que lo pida.
pub fn medidas_reales() {
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub fn pantallas() -> Vec<Pantalla> {
    unsafe extern "system" fn una(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let mut i = MONITORINFOEXW::default();
        i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        unsafe {
            if GetMonitorInfoW(m, &mut i as *mut _ as _).as_bool() {
                let r = i.monitorInfo.rcMonitor;
                let dc = CreateDCW(None, PCWSTR(i.szDevice.as_ptr()), None, None);
                let mm = if dc.is_invalid() { (0, 0) } else { (GetDeviceCaps(Some(dc), HORZSIZE), GetDeviceCaps(Some(dc), VERTSIZE)) };
                if !dc.is_invalid() {
                    let _ = DeleteDC(dc);
                }
                let nombre = String::from_utf16_lossy(&i.szDevice).trim_end_matches('\0').to_string();
                (*(l.0 as *mut Vec<Pantalla>)).push(Pantalla { nombre, x: r.left, y: r.top, ancho: r.right - r.left, alto: r.bottom - r.top, principal: i.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0, mm });
            }
        }
        true.into()
    }
    let mut l: Vec<Pantalla> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(una), LPARAM(&mut l as *mut _ as isize));
    }
    l
}

/// Escritorio completo, con todas las pantallas.
pub fn todas() -> Pantalla {
    let m = |i| unsafe { GetSystemMetrics(i) };
    Pantalla { nombre: "*".into(), x: m(SM_XVIRTUALSCREEN), y: m(SM_YVIRTUALSCREEN), ancho: m(SM_CXVIRTUALSCREEN), alto: m(SM_CYVIRTUALSCREEN), principal: false, mm: (0, 0) }
}

/// La pantalla de la propia tableta: la que mide lo mismo o, si el monitor no dice bien su medida, la
/// única que no es la principal.
pub fn propia(m: &super::Modelo, l: &[Pantalla]) -> Option<usize> {
    if !m.con_pantalla() {
        return None;
    }
    let cerca = |a: i32, b: f32| (a as f32 - b).abs() <= b * 0.05;
    let mide = |p: &Pantalla| cerca(p.mm.0.max(p.mm.1), m.ancho.max(m.alto)) && cerca(p.mm.0.min(p.mm.1), m.ancho.min(m.alto));
    // Un notebook puede medir igual: ahí la principal es la suya.
    let otras = || l.iter().enumerate().filter(|p| !p.1.principal);
    otras().find(|p| mide(p.1)).or(l.iter().enumerate().find(|p| mide(p.1))).or(otras().next().filter(|_| l.len() == 2)).map(|p| p.0)
}

/// La elegida. Sin elegir, o si no está conectada, la de la tableta y si no, la principal.
pub fn elegida(m: &super::Modelo, n: Option<&str>, l: &[Pantalla]) -> Pantalla {
    if n == Some("*") || l.is_empty() {
        return todas();
    }
    let i = l.iter().position(|p| Some(p.nombre.as_str()) == n).or_else(|| propia(m, l)).or(l.iter().position(|p| p.principal)).unwrap_or(0);
    l[i].clone()
}

/// Lo que se ve ahora en una pantalla, achicado: ancho, alto y colores RGBA. Queda solo en memoria.
pub fn captura(p: &Pantalla) -> Option<(usize, usize, Vec<u8>)> {
    medidas_reales();
    if p.ancho <= 0 || p.alto <= 0 {
        return None;
    }
    let k = (720.0 / p.ancho.max(p.alto) as f32).min(1.0);
    let (w, h) = (((p.ancho as f32 * k) as i32).max(1), ((p.alto as f32 * k) as i32).max(1));
    let mut b = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let origen = GetDC(None);
        let dc = CreateCompatibleDC(Some(origen));
        let mapa = CreateCompatibleBitmap(origen, w, h);
        let antes = SelectObject(dc, mapa.into());
        SetStretchBltMode(dc, HALFTONE);
        let bien = StretchBlt(dc, 0, 0, w, h, Some(origen), p.x, p.y, p.ancho, p.alto, SRCCOPY).as_bool();
        SelectObject(dc, antes);
        // Alto negativo: de arriba hacia abajo.
        let mut i = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let filas = if bien { GetDIBits(dc, mapa, 0, h as u32, Some(b.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS) } else { 0 };
        let _ = DeleteObject(mapa.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, origen);
        if filas != h {
            return None;
        }
    }
    for c in b.as_chunks_mut::<4>().0 {
        *c = [c[2], c[1], c[0], 255];
    }
    Some((w as usize, h as usize, b))
}

struct Aparato(HSYNTHETICPOINTERDEVICE);

impl Drop for Aparato {
    fn drop(&mut self) {
        unsafe { DestroySyntheticPointerDevice(self.0) };
    }
}

const PRESION: u32 = 1;
const INCLINA_X: u32 = 4;
const INCLINA_Y: u32 = 8;
const BARRIL: u32 = 1;
const INVERTIDO: u32 = 2;
const BORRADOR: u32 = 4;

#[derive(Default)]
pub struct Salida {
    aparato: Option<Aparato>,
    ultimo: Option<POINTER_PEN_INFO>,
    toca: bool,
    /// Lo que se movió y todavía no llega a un píxel.
    resto: (f32, f32),
}

// El aparato es un número que vale para todo el proceso, y el último lápiz no lleva punteros puestos.
unsafe impl Send for Salida {}

fn mouse(x: i32, y: i32, f: MOUSE_EVENT_FLAGS) {
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: x, dy: y, dwFlags: f, ..Default::default() } } };
    unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
}

/// Marcas de cada momento del lápiz.
fn marcas(tocaba: bool, toca: bool) -> POINTER_FLAGS {
    match (tocaba, toca) {
        (false, true) => POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_DOWN,
        (true, true) => POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_UPDATE,
        (true, false) => POINTER_FLAG_INRANGE | POINTER_FLAG_UP,
        (false, false) => POINTER_FLAG_INRANGE | POINTER_FLAG_UPDATE,
    }
}

impl Salida {
    fn mandar(&mut self, p: POINTER_PEN_INFO) -> bool {
        unsafe {
            if self.aparato.is_none() {
                self.aparato = CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_DEFAULT).ok().map(Aparato);
            }
            let Some(a) = &self.aparato else { return false };
            let i = POINTER_TYPE_INFO { r#type: PT_PEN, Anonymous: POINTER_TYPE_INFO_0 { penInfo: p } };
            InjectSyntheticPointerInput(a.0, &[i]).is_ok()
        }
    }

    pub fn lapiz(&mut self, (x, y): (f32, f32), fuerza: Option<f32>, inclinacion: (i32, i32), barril: bool, borrador: bool) {
        // Para Windows la otra punta es otra herramienta: la anterior tiene que alejarse primero.
        if self.ultimo.is_some_and(|u| (u.penFlags & INVERTIDO != 0) != borrador) {
            self.soltar();
        }
        let mut p = POINTER_PEN_INFO::default();
        p.pointerInfo.pointerType = PT_PEN;
        p.pointerInfo.pointerFlags = marcas(self.toca, fuerza.is_some());
        p.pointerInfo.ptPixelLocation = POINT { x: x.round() as i32, y: y.round() as i32 };
        p.penMask = PRESION | INCLINA_X | INCLINA_Y;
        p.pressure = fuerza.map_or(0, |f| (f * 1024.0).round().clamp(1.0, 1024.0) as u32);
        (p.tiltX, p.tiltY) = (inclinacion.0.clamp(-90, 90), inclinacion.1.clamp(-90, 90));
        p.penFlags = if barril { BARRIL } else { 0 } | if !borrador { 0 } else if fuerza.is_some() { INVERTIDO | BORRADOR } else { INVERTIDO };
        if self.mandar(p) {
            self.toca = fuerza.is_some();
            self.ultimo = Some(p);
        } else {
            // Windows canceló el trazo, por ejemplo al bloquear la pantalla: se empieza de nuevo.
            self.toca = false;
            self.ultimo = None;
        }
    }

    pub fn absoluto(&mut self, (x, y): (f32, f32), toca: bool) {
        let t = todas();
        let n = |v: f32, desde: i32, largo: i32| ((v - desde as f32) * 65535.0 / (largo - 1).max(1) as f32).round() as i32;
        let f = MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | self.pulsar(toca);
        mouse(n(x, t.x, t.ancho), n(y, t.y, t.alto), f);
    }

    pub fn relativo(&mut self, x: f32, y: f32, toca: bool) {
        self.resto = (self.resto.0 + x, self.resto.1 + y);
        let (dx, dy) = (self.resto.0.trunc(), self.resto.1.trunc());
        self.resto = (self.resto.0 - dx, self.resto.1 - dy);
        let f = MOUSEEVENTF_MOVE | self.pulsar(toca);
        if dx != 0.0 || dy != 0.0 || f != MOUSEEVENTF_MOVE {
            mouse(dx as i32, dy as i32, f);
        }
    }

    fn pulsar(&mut self, toca: bool) -> MOUSE_EVENT_FLAGS {
        let f = match (self.toca, toca) {
            (false, true) => MOUSEEVENTF_LEFTDOWN,
            (true, false) => MOUSEEVENTF_LEFTUP,
            _ => MOUSE_EVENT_FLAGS(0),
        };
        self.toca = toca;
        f
    }

    /// Windows da por perdido a un lápiz que deja de informar.
    pub fn repetir(&mut self) {
        if let Some(mut p) = self.ultimo {
            p.pointerInfo.pointerFlags = marcas(self.toca, self.toca);
            self.mandar(p);
        }
    }

    pub fn soltar(&mut self) {
        if let Some(mut p) = self.ultimo.take() {
            if self.toca {
                p.pressure = 0;
                p.pointerInfo.pointerFlags = marcas(true, false);
                self.mandar(p);
            }
            p.pointerInfo.pointerFlags = POINTER_FLAG_UPDATE;
            self.mandar(p);
        } else if self.toca {
            mouse(0, 0, MOUSEEVENTF_LEFTUP);
        }
        self.toca = false;
        self.resto = (0.0, 0.0);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Pinta una ventanita de cuatro colores en cada pantalla y la busca en la imagen tomada.
    #[test]
    #[ignore]
    fn captura_real() {
        use windows::core::w;
        medidas_reales();
        for p in pantallas() {
            let (x, y) = (p.x + p.ancho / 2 - 100, p.y + p.alto / 2 - 100);
            let colores = [[200u8, 30, 30], [30, 200, 30], [30, 30, 200], [200, 200, 30]];
            let antes = std::time::Instant::now();
            let (w, h, b) = unsafe {
                let v = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP | WS_VISIBLE, x, y, 200, 200, None, None, None, None).unwrap();
                let dc = GetDC(Some(v));
                for (i, c) in colores.iter().enumerate() {
                    let (a, o) = (i as i32 % 2 * 100, i as i32 / 2 * 100);
                    let t = CreateSolidBrush(windows::Win32::Foundation::COLORREF(u32::from_le_bytes([c[0], c[1], c[2], 0])));
                    FillRect(dc, &RECT { left: a, top: o, right: a + 100, bottom: o + 100 }, t);
                    let _ = DeleteObject(t.into());
                }
                let _ = GdiFlush();
                std::thread::sleep(std::time::Duration::from_millis(150));
                let r = captura(&p).unwrap();
                ReleaseDC(Some(v), dc);
                let _ = DestroyWindow(v);
                r
            };
            println!("{}: {w}x{h} en {:?}", p.nombre, antes.elapsed());
            for (i, c) in colores.iter().enumerate() {
                let (px, py) = (p.ancho / 2 - 50 + i as i32 % 2 * 100, p.alto / 2 - 50 + i as i32 / 2 * 100);
                let q = (py as usize * h / p.alto as usize * w + px as usize * w / p.ancho as usize) * 4;
                assert!((0..3).all(|k| b[q + k].abs_diff(c[k]) < 12), "{i}: {:?}", &b[q..q + 4]);
            }
        }
    }

    /// Dibuja sobre una ventanita propia en cada pantalla y mira qué recibió: lugar, presión e inclinación.
    #[test]
    #[ignore]
    fn lapiz_real() {
        use windows::core::w;
        medidas_reales();
        let mut s = Salida::default();
        for p in pantallas() {
            let (x, y) = (p.x + p.ancho / 2 - 150, p.y + p.alto / 2 - 100);
            let mut recibido = Vec::new();
            unsafe {
                // El último estilo es SS_NOTIFY: sin él, un STATIC deja pasar los toques a lo de atrás.
                let v = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE, w!("STATIC"), w!("prueba"), WS_POPUP | WS_VISIBLE | WINDOW_STYLE(0x100), x, y, 300, 200, None, None, None, None).unwrap();
                let mut atender = |s: &mut Salida, q: (f32, f32), f: Option<f32>, borra: bool| {
                    s.lapiz(q, f, (20, -10), false, borra);
                    assert!(s.ultimo.is_some(), "Windows rechazó el lápiz");
                    std::thread::sleep(std::time::Duration::from_millis(30));
                    let mut m = MSG::default();
                    let fin = std::time::Instant::now() + std::time::Duration::from_millis(200);
                    while std::time::Instant::now() < fin && PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        // Sin esto, el pedido de dibujar la ventana vuelve para siempre.
                        DispatchMessageW(&m);
                        let mut i = POINTER_PEN_INFO::default();
                        if m.hwnd == v && matches!(m.message, WM_POINTERUPDATE | WM_POINTERDOWN | WM_POINTERUP) && GetPointerPenInfo(m.wParam.0 as u32 & 0xFFFF, &mut i).is_ok() {
                            let l = i.pointerInfo.ptPixelLocation;
                            recibido.push((l.x, l.y, i.pressure, i.tiltX, i.tiltY, i.penFlags));
                        }
                    }
                };
                atender(&mut s, ((x + 20) as f32, (y + 20) as f32), None, false);
                std::thread::sleep(std::time::Duration::from_millis(250));
                let en = |dx: i32, dy: i32| ((x + dx) as f32, (y + dy) as f32);
                atender(&mut s, en(100, 100), None, false);
                atender(&mut s, en(110, 100), Some(0.5), false);
                atender(&mut s, en(140, 120), Some(1.0), false);
                atender(&mut s, en(150, 120), None, false);
                atender(&mut s, en(155, 130), None, true);
                atender(&mut s, en(160, 130), Some(0.25), true);
                atender(&mut s, en(160, 130), None, true);
                s.soltar();
                let _ = DestroyWindow(v);
            }
            println!("{} {recibido:?}", p.nombre);
            for (dx, dy, presion, marca) in [(110, 100, 512, 0), (140, 120, 1024, 0), (160, 130, 256, INVERTIDO | BORRADOR)] {
                assert!(recibido.contains(&(x + dx, y + dy, presion, 20, -10, marca)), "falta {dx},{dy} en {}", p.nombre);
            }
        }
    }
}
