//! Proceso sin ventana que mantiene botones, teclas y conteo con la app cerrada.
//! El aviso con nombre existe solo mientras ese proceso vive: así se lo encuentra y se lo termina.

use crate::config::Config;
use crate::{raton, tabletas, teclas};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::*;

use crate::tema::{AVISO, AVISOS};

/// Queda trabajando hasta que se abre la ventana.
pub fn quedarse(c: &Config) {
    unsafe {
        let Ok(h) = CreateEventW(None, true, false, AVISO) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        // Las teclas van primero: los botones del mouse también pueden usar macros.
        let ajustes = if c.teclado.en_fondo() { c.teclado.clone() } else { teclas::Ajustes { macros: c.teclado.macros.clone(), ..Default::default() } };
        let mut t = teclas::Control::iniciar(&ajustes, || {});
        let mut r = c.raton_en_fondo().then(|| raton::Control::iniciar(c.raton.clone(), || {}));
        let maneja = c.tabletas.values().any(|t| t.maneja);
        let mut d = maneja.then(|| tabletas::Control::iniciar(c.tabletas.clone(), || {}));
        WaitForSingleObject(h, INFINITE);
        if let Some(d) = &mut d {
            d.cerrar();
        }
        // La ventana toma el mando: los botones quedan como están.
        if let Some(r) = &mut r {
            r.cerrar(false);
        }
        t.cerrar();
    }
}

/// Termina el proceso de fondo, si hay, y espera a que suelte el mouse.
pub fn relevar() {
    let limite = Instant::now() + Duration::from_secs(3);
    while Instant::now() < limite {
        // También los de los nombres anteriores: dos procesos se pisarían.
        let mut queda = false;
        for a in AVISOS {
            unsafe {
                if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, a) {
                    let _ = SetEvent(h);
                    let _ = CloseHandle(h);
                    queda = true;
                }
            }
        }
        if !queda {
            return;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

pub fn lanzar() -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?).arg("--fondo").spawn().map(drop)
}
