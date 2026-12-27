//! Preferencias en `config.json`, junto al ejecutable, e inicio con Windows.

use crate::camara::{Formato, Perfil};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, w};

/// Lo que se guarda de cada modelo de cámara: los rangos de una no sirven en otra.
#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Webcam {
    pub perfiles: BTreeMap<String, Perfil>,
    /// Perfil que se aplica al abrir la app y al iniciar Windows.
    pub predeterminado: Option<String>,
    pub formato: Option<Formato>,
    pub espejo: bool,
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Por fabricante y modelo, como `1532:0e03`.
    pub camaras: BTreeMap<String, Webcam>,
    /// Cámara elegida, si hay varias.
    pub camara: Option<String>,
    // Los cuatro que siguen son de la versión 1.0.0, que solo manejaba la Kiyo. Se leen y se pasan a `camaras`.
    #[serde(skip_serializing)]
    perfiles: BTreeMap<String, Perfil>,
    #[serde(skip_serializing)]
    predeterminado: Option<String>,
    #[serde(skip_serializing)]
    formato: Option<Formato>,
    #[serde(skip_serializing)]
    espejo: bool,
    pub conectar_a50: bool,
    /// Ajustes del mouse que la app mantiene.
    pub raton: crate::raton::Elegido,
    /// No mantener los botones del mouse con la ventana cerrada.
    pub raton_solo_ventana: bool,
    /// Teclas, botones de cualquier mouse, macros y mapa de calor.
    pub teclado: crate::teclas::Ajustes,
    /// Pedales, marchas y giro de cada volante, por fabricante y modelo.
    pub volantes: BTreeMap<String, crate::volantes::Aprendido>,
    /// Lo elegido para cada tableta gráfica, por modelo.
    pub tabletas: BTreeMap<String, crate::tabletas::Ajustes>,
    /// Clave del tema elegido.
    pub tema: Option<String>,
    /// Colores y dibujos del tema personalizado.
    pub personal: crate::tema::Personal,
    /// No buscar versiones nuevas al abrir.
    pub no_buscar: bool,
    /// Abrir sin la animación del trébol.
    pub sin_entrada: bool,
    /// Lo que está plegado en el menú: «Auriculares» o el nombre de cada auricular.
    pub plegados: std::collections::BTreeSet<String>,
    /// Mejor marca de la prueba de tecleo, por duración en segundos.
    pub marcas: BTreeMap<u16, u16>,
    /// Identificadores de los dispositivos de audio en el orden elegido.
    pub orden_audio: Vec<String>,
}

/// Carpeta de datos de Windows, para cuando no se puede guardar junto al programa.
fn respaldo() -> Option<PathBuf> {
    let datos = PathBuf::from(std::env::var_os("APPDATA")?);
    let nueva = datos.join(crate::tema::NOMBRE);
    // Con el nombre anterior de la app: se muda entera, con el mapa de calor.
    let vieja = datos.join("LuckyGamingHub");
    if vieja.is_dir() && !nueva.exists() && std::fs::rename(&vieja, &nueva).is_err() {
        return Some(vieja);
    }
    Some(nueva)
}

/// ¿Lo que se guarde ahí va a seguir estando? Abierto desde el zip, Windows usa una carpeta temporal.
fn duradera(carpeta: &Path, temporal: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
    if real(carpeta).starts_with(real(temporal)) {
        return false;
    }
    let prueba = carpeta.join(format!("escritura-{}.tmp", std::process::id()));
    let si = std::fs::write(&prueba, b"").is_ok();
    let _ = std::fs::remove_file(prueba);
    si
}

/// Dónde se guarda todo: junto al programa, o en la carpeta de datos si ahí se perdería.
pub fn carpeta() -> &'static Path {
    static C: OnceLock<PathBuf> = OnceLock::new();
    C.get_or_init(|| {
        let junto = std::env::current_exe().unwrap_or_default().parent().map(PathBuf::from).unwrap_or_default();
        if duradera(&junto, &std::env::temp_dir()) {
            return junto;
        }
        respaldo().filter(|r| std::fs::create_dir_all(r).is_ok()).unwrap_or(junto)
    })
}

fn ruta() -> PathBuf {
    carpeta().join("config.json")
}

impl Config {
    pub fn leer() -> Self {
        let r = ruta();
        // Si antes se abrió desde el zip y ahora desde su carpeta, sigue con lo que ya se había elegido.
        let previa = || std::fs::read(respaldo()?.join("config.json")).ok();
        let Some(t) = std::fs::read(&r).ok().or_else(previa) else { return Self::nueva() };
        Self::de(&t).unwrap_or_else(|| {
            // No se pisa un archivo dañado: puede tener perfiles rescatables.
            let _ = std::fs::rename(&r, r.with_extension("dañado.json"));
            Self::nueva()
        })
    }

    /// La primera vez que se abre.
    fn nueva() -> Self {
        Self { tema: Some(crate::tema::INICIAL.into()), ..Default::default() }
    }

    fn de(t: &[u8]) -> Option<Self> {
        let mut c: Self = serde_json::from_slice(t).ok()?;
        // Hasta la 1.1.1 no elegir era usar el de servales: quien ya lo tenía lo conserva.
        c.tema.get_or_insert("serval".into());
        let vieja = Webcam { perfiles: std::mem::take(&mut c.perfiles), predeterminado: c.predeterminado.take(), formato: c.formato.take(), espejo: std::mem::take(&mut c.espejo) };
        if vieja != Webcam::default() {
            c.camaras.entry(crate::camara::KIYO.into()).or_insert(vieja);
        }
        Some(c)
    }

    pub fn guardar(&self) -> Result<(), String> {
        let t = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = ruta().with_extension("tmp");
        std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, ruta())).map_err(|e| e.to_string())
    }

    /// ¿Hace falta el proceso de fondo cuando no hay ventana?
    pub fn en_fondo(&self) -> bool {
        self.raton_en_fondo() || self.teclado.en_fondo() || self.tabletas.values().any(|t| t.maneja)
    }

    pub fn raton_en_fondo(&self) -> bool {
        !self.raton.botones.is_empty() && !self.raton_solo_ventana
    }

    /// El perfil «Al abrir» de cada modelo de cámara que tiene uno.
    pub fn perfiles_iniciales(&self) -> BTreeMap<String, Perfil> {
        self.camaras.iter().filter_map(|(m, c)| Some((m.clone(), c.perfiles.get(c.predeterminado.as_ref()?)?.clone()))).collect()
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pasa_lo_de_la_version_anterior() {
        let c = Config::de(r#"{"perfiles":{"Noche":{"brillo":[90,false]}},"predeterminado":"Noche","formato":{"ancho":1280,"alto":720,"fps":60},"espejo":true,"tema":"gatos"}"#.as_bytes()).unwrap();
        let k = &c.camaras["1532:0e03"];
        assert!(k.espejo && k.formato.is_some_and(|f| f.fps == 60));
        assert_eq!(c.perfiles_iniciales()["1532:0e03"]["brillo"], (90, false));
        // Se guarda en el lugar nuevo y se vuelve a leer igual, con su tema.
        let t = serde_json::to_vec(&c).unwrap();
        assert!(Config::de(&t).unwrap() == c && c.tema.as_deref() == Some("gatos"));
        assert_eq!((Config::de(b"{}").unwrap().tema.as_deref(), Config::nueva().tema.as_deref()), (Some("serval"), Some("treboles")));
        assert!(Config::de(b"{}").unwrap().camaras.is_empty() && Config::de(b"{").is_none());
    }

    #[test]
    fn no_guarda_donde_se_perderia() {
        let base = std::env::current_exe().unwrap().parent().unwrap().join(format!("prueba-carpeta-{}", std::process::id()));
        let zip = base.join("Temp1_LuckyHub.zip");
        std::fs::create_dir_all(&zip).unwrap();
        assert!(!duradera(&zip, &base));
        assert!(duradera(&zip, &base.join("otra")));
        assert!(!duradera(&base.join("no existe"), &base.join("otra")));
        assert_eq!(std::fs::read_dir(&zip).unwrap().count(), 0);
        std::fs::remove_dir_all(base).unwrap();
    }
}
