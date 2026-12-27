//! Lo que puede hacer un botón o una tecla reasignada, y cómo se ejecuta en Windows.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Accion {
    Nada,
    /// Botón de mouse estándar: 1 izquierdo, 2 derecho, 3 rueda, 4 atrás, 5 adelante. Lo envía el propio mouse.
    Clic(u8),
    /// Pasa al siguiente de los valores rápidos.
    CicloDpi,
    /// Códigos de tecla de Windows. Quedan apretadas mientras se aprieta el botón.
    Teclas(Vec<u16>),
    Abrir(PathBuf),
    /// Escribe el texto de una vez.
    Texto(String),
    /// Macro grabada, por nombre.
    Macro(String),
    /// El lápiz de una tableta borra mientras se aprieta. Lo hace la propia tableta.
    Borrador,
}

const CTRL: u16 = 0x11;
const MAYUS: u16 = 0x10;
const ALT: u16 = 0x12;
const WIN: u16 = 0x5B;

/// (grupo, nombre, teclas)
pub const ATAJOS: [(&str, &str, &[u16]); 24] = [
    ("Edición", "Copiar", &[CTRL, b'C' as u16]),
    ("Edición", "Pegar", &[CTRL, b'V' as u16]),
    ("Edición", "Cortar", &[CTRL, b'X' as u16]),
    ("Edición", "Deshacer", &[CTRL, b'Z' as u16]),
    ("Edición", "Rehacer", &[CTRL, b'Y' as u16]),
    ("Dibujo", "Acercar", &[CTRL, 0xBB]),
    ("Dibujo", "Alejar", &[CTRL, 0xBD]),
    ("Dibujo", "Tamaño real", &[CTRL, b'0' as u16]),
    ("Dibujo", "Guardar", &[CTRL, b'S' as u16]),
    ("Multimedia", "Reproducir o pausar", &[0xB3]),
    ("Multimedia", "Pista siguiente", &[0xB0]),
    ("Multimedia", "Pista anterior", &[0xB1]),
    ("Multimedia", "Subir volumen", &[0xAF]),
    ("Multimedia", "Bajar volumen", &[0xAE]),
    ("Multimedia", "Silenciar", &[0xAD]),
    ("Windows", "Recorte de pantalla", &[WIN, MAYUS, b'S' as u16]),
    ("Windows", "Mostrar escritorio", &[WIN, b'D' as u16]),
    ("Windows", "Vista de tareas", &[WIN, 0x09]),
    ("Windows", "Cerrar ventana", &[ALT, 0x73]),
    ("Navegador", "Nueva pestaña", &[CTRL, b'T' as u16]),
    ("Navegador", "Cerrar pestaña", &[CTRL, b'W' as u16]),
    ("Navegador", "Reabrir pestaña", &[CTRL, MAYUS, b'T' as u16]),
    ("Navegador", "Pestaña siguiente", &[CTRL, 0x09]),
    ("Navegador", "Pestaña anterior", &[CTRL, MAYUS, 0x09]),
];

/// Teclas que Windows distingue con la marca «extendida».
fn extendida(t: u16) -> bool {
    matches!(t, 0x21..=0x28 | 0x2C..=0x2E | 0x5B..=0x5D | 0x6F | 0x90 | 0xA3 | 0xA5 | 0xAD..=0xB3)
}

pub fn nombre_tecla(t: u16) -> String {
    match t {
        CTRL => "Ctrl".into(),
        MAYUS => "Mayús".into(),
        ALT => "Alt".into(),
        WIN => "Win".into(),
        0x08 => "Retroceso".into(),
        0x09 => "Tab".into(),
        0x0D => "Intro".into(),
        0x20 => "Espacio".into(),
        0x21 => "Re Pág".into(),
        0x22 => "Av Pág".into(),
        0x23 => "Fin".into(),
        0x24 => "Inicio".into(),
        0x25 => "Izquierda".into(),
        0x26 => "Arriba".into(),
        0x27 => "Derecha".into(),
        0x28 => "Abajo".into(),
        0x2D => "Insertar".into(),
        0x2E => "Suprimir".into(),
        0x30..=0x39 | 0x41..=0x5A => (t as u8 as char).to_string(),
        0x70..=0x87 => format!("F{}", t - 0x6F),
        0xA0 | 0xA1 => "Mayús".into(),
        0xA2 | 0xA3 => "Ctrl".into(),
        0xA4 => "Alt".into(),
        0xA5 => "Alt Gr".into(),
        0x14 => "Bloq Mayús".into(),
        0x1B => "Esc".into(),
        0x60..=0x69 => format!("Num {}", t - 0x60),
        t => match ATAJOS.iter().find(|a| a.2 == [t]) {
            Some(a) => a.1.into(),
            None => {
                let scan = unsafe { MapVirtualKeyW(t as u32, MAPVK_VK_TO_VSC) } as u16;
                if scan == 0 { format!("tecla {t:#04x}") } else { crate::teclas::nombre(scan & 0xFF | if extendida(t) { crate::teclas::EXT } else { 0 }) }
            }
        },
    }
}

impl Accion {
    pub fn nombre(&self) -> String {
        match self {
            Accion::Nada => "No hacer nada".into(),
            Accion::Borrador => "Borrar mientras se aprieta".into(),
            Accion::Clic(1) => "Clic".into(),
            Accion::Clic(2) => "Clic derecho".into(),
            Accion::Clic(3) => "Clic con la rueda".into(),
            Accion::Clic(4) => "Atrás".into(),
            Accion::Clic(5) => "Adelante".into(),
            Accion::Clic(n) => format!("Botón {n}"),
            Accion::CicloDpi => "Cambiar DPI".into(),
            Accion::Teclas(t) => match ATAJOS.iter().find(|a| a.2 == t.as_slice()) {
                Some(a) => a.1.into(),
                None => t.iter().map(|t| nombre_tecla(*t)).collect::<Vec<_>>().join(" + "),
            },
            Accion::Abrir(p) => format!("Abrir {}", p.file_stem().unwrap_or_default().to_string_lossy()),
            Accion::Texto(t) => format!("Escribir «{}»", t.lines().next().unwrap_or_default()),
            Accion::Macro(n) => format!("Macro «{n}»"),
        }
    }
}

/// Aprieta las teclas en orden, o las suelta en el orden inverso.
pub fn teclas(l: &[u16], apretar: bool) {
    if l.is_empty() {
        return;
    }
    let una = |t: &u16| {
        let mut f = KEYBD_EVENT_FLAGS(0);
        if extendida(*t) {
            f |= KEYEVENTF_EXTENDEDKEY;
        }
        if !apretar {
            f |= KEYEVENTF_KEYUP;
        }
        // Algunos juegos miran el código físico y no el de Windows.
        let wscan = unsafe { MapVirtualKeyW(*t as u32, MAPVK_VK_TO_VSC) } as u16;
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(*t), wScan: wscan, dwFlags: f, ..Default::default() } } }
    };
    let i: Vec<INPUT> = if apretar { l.iter().map(una).collect() } else { l.iter().rev().map(una).collect() };
    unsafe { SendInput(&i, size_of::<INPUT>() as i32) };
}

/// Botones 1, 2 (derecho), 3 (rueda), 4 y 5 (laterales).
pub fn clic(n: u8, apretar: bool) {
    let (f, dato) = match (n, apretar) {
        (1, true) => (MOUSEEVENTF_LEFTDOWN, 0),
        (1, false) => (MOUSEEVENTF_LEFTUP, 0),
        (2, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (2, false) => (MOUSEEVENTF_RIGHTUP, 0),
        (3, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (3, false) => (MOUSEEVENTF_MIDDLEUP, 0),
        (4 | 5, true) => (MOUSEEVENTF_XDOWN, n as u32 - 3),
        (4 | 5, false) => (MOUSEEVENTF_XUP, n as u32 - 3),
        _ => return,
    };
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: dato, dwFlags: f, ..Default::default() } } };
    unsafe { SendInput(&[i], size_of::<INPUT>() as i32) };
}

/// Manda los caracteres tal cual, sin pasar por la distribución del teclado.
pub fn escribir(t: &str) {
    let mut i = Vec::new();
    for c in t.replace("\r\n", "\n").encode_utf16() {
        for arriba in [false, true] {
            let sube = if arriba { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
            // El salto de línea tiene que ser la tecla Intro para que los programas lo entiendan.
            let ki = if c == 10 { KEYBDINPUT { wVk: VK_RETURN, wScan: 0x1C, dwFlags: sube, ..Default::default() } } else { KEYBDINPUT { wScan: c, dwFlags: KEYEVENTF_UNICODE | sube, ..Default::default() } };
            i.push(INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } });
        }
    }
    for l in i.chunks(64) {
        unsafe { SendInput(l, size_of::<INPUT>() as i32) };
    }
}

/// Velocidad del puntero (1 a 20) y si Windows lo acelera.
pub fn puntero() -> Option<(u32, bool)> {
    let (mut v, mut m) = (0u32, [0i32; 3]);
    unsafe {
        SystemParametersInfoW(SPI_GETMOUSESPEED, 0, Some(&mut v as *mut _ as _), Default::default()).ok()?;
        SystemParametersInfoW(SPI_GETMOUSE, 0, Some(m.as_mut_ptr() as _), Default::default()).ok()?;
    }
    Some((v, m[2] != 0))
}

pub fn poner_puntero(v: u32, precision: bool) -> bool {
    // Los umbrales son los que pone el panel de control.
    let mut m = if precision { [6i32, 10, 1] } else { [0; 3] };
    let guardar = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
    unsafe {
        // En esta orden el valor va en lugar del puntero.
        SystemParametersInfoW(SPI_SETMOUSESPEED, 0, Some(v.clamp(1, 20) as usize as *mut _), guardar).is_ok()
            && (puntero().is_some_and(|p| p.1 == precision) || SystemParametersInfoW(SPI_SETMOUSE, 0, Some(m.as_mut_ptr() as _), guardar).is_ok())
    }
}

pub fn abrir(p: &Path) -> Result<(), String> {
    let archivo = HSTRING::from(p);
    let carpeta = HSTRING::from(p.parent().unwrap_or(p));
    let r = unsafe { ShellExecuteW(None, PCWSTR::null(), &archivo, PCWSTR::null(), &carpeta, SW_SHOWNORMAL) };
    // Por diseño de Windows, más de 32 es éxito.
    if r.0 as usize > 32 { Ok(()) } else { Err(format!("No se pudo abrir {}", p.display())) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        assert_eq!(Accion::Teclas(vec![CTRL, b'C' as u16]).nombre(), "Copiar");
        assert_eq!(Accion::Teclas(vec![CTRL, ALT, 0x70]).nombre(), "Ctrl + Alt + F1");
        assert_eq!(Accion::Abrir(r"C:\Juegos\Mi juego.exe".into()).nombre(), "Abrir Mi juego");
    }

    /// F24 no hace nada en Windows: sirve para comprobar que la tecla se aprieta y se suelta.
    #[test]
    #[ignore]
    fn tecla_real() {
        let baja = || unsafe { GetAsyncKeyState(0x87) } as u16 & 0x8000 != 0;
        teclas(&[0x87], true);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let durante = baja();
        teclas(&[0x87], false);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(durante && !baja());
    }
}
