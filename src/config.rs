//! Preferencias en `config.json`, junto al ejecutable, e inicio con Windows.

use crate::camara::{Formato, Perfil};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub perfiles: BTreeMap<String, Perfil>,
    /// Perfil de la Kiyo que se aplica al abrir la app y al iniciar Windows.
    pub predeterminado: Option<String>,
    pub formato: Option<Formato>,
    pub espejo: bool,
    pub conectar_a50: bool,
    /// Ajustes del mouse que la app mantiene.
    pub raton: crate::raton::Elegido,
    /// No mantener los botones del mouse con la ventana cerrada.
    pub raton_solo_ventana: bool,
    /// Teclas, botones de cualquier mouse, macros y mapa de calor.
    pub teclado: crate::teclas::Ajustes,
    /// Pedales, marchas y giro de cada volante, por fabricante y modelo.
    pub volantes: BTreeMap<String, crate::volantes::Aprendido>,
    /// Clave del tema elegido.
    pub tema: Option<String>,
    /// No buscar versiones nuevas al abrir.
    pub no_buscar: bool,
    /// Abrir sin la animación del serval.
    pub sin_entrada: bool,
    /// Lo que está plegado en el menú: «Auriculares» o el nombre de cada auricular.
    pub plegados: std::collections::BTreeSet<String>,
    /// Mejor marca de la prueba de tecleo, por duración en segundos.
    pub marcas: BTreeMap<u16, u16>,
    /// Identificadores de los dispositivos de audio en el orden elegido.
    pub orden_audio: Vec<String>,
}

fn ruta() -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name("config.json")
}

impl Config {
    pub fn leer() -> Self {
        let r = ruta();
        let Ok(t) = std::fs::read(&r) else { return Self::default() };
        serde_json::from_slice(&t).unwrap_or_else(|_| {
            // No se pisa un archivo dañado: puede tener perfiles rescatables.
            let _ = std::fs::rename(&r, r.with_extension("dañado.json"));
            Self::default()
        })
    }

    pub fn guardar(&self) -> Result<(), String> {
        let t = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = ruta().with_extension("tmp");
        std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, ruta())).map_err(|e| e.to_string())
    }

    /// ¿Hace falta el proceso de fondo cuando no hay ventana?
    pub fn en_fondo(&self) -> bool {
        self.raton_en_fondo() || self.teclado.en_fondo()
    }

    pub fn raton_en_fondo(&self) -> bool {
        !self.raton.botones.is_empty() && !self.raton_solo_ventana
    }

    pub fn perfil_inicial(&self) -> Option<Perfil> {
        self.perfiles.get(self.predeterminado.as_ref()?).cloned()
    }
}

const CLAVE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALOR: PCWSTR = crate::tema::REGISTRO;

pub fn inicia_con_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, CLAVE, VALOR, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}

/// Pasa al nombre nuevo el inicio con Windows que dejaron las versiones anteriores de esta app.
pub fn mudar_inicio() {
    for v in crate::tema::REGISTROS_VIEJOS {
        unsafe {
            if RegGetValueW(HKEY_CURRENT_USER, CLAVE, v, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS && iniciar_con_windows(true).is_ok() {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, CLAVE, v);
            }
        }
    }
}

/// Al iniciar sesión se aplica el perfil y el programa se cierra: no queda nada residente.
pub fn iniciar_con_windows(si: bool) -> Result<(), String> {
    let r = unsafe {
        if si {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let t = HSTRING::from(format!("\"{}\" --aplicar", exe.display()));
            let bytes = (t.len() as u32 + 1) * 2;
            RegSetKeyValueW(HKEY_CURRENT_USER, CLAVE, VALOR, REG_SZ.0, Some(t.as_ptr() as _), bytes)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, CLAVE, VALOR)
        }
    };
    r.ok().map_err(|e| e.message())
}
