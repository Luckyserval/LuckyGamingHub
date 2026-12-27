//! Busca versiones nuevas en GitHub y, si se acepta, cambia el ejecutable.
//!
//! Solo consulta la última versión publicada: no manda ningún dato del equipo. Lo que baja se
//! compara con la huella SHA-256 que informa GitHub antes de usarlo.

use serde::Deserialize;
use std::path::Path;
use std::sync::{Arc, Mutex};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::core::{HSTRING, PCWSTR, w};

/// El repositorio conserva el nombre anterior de la app: las versiones hasta la 1.1.1 no aceptan otro.
const REPO: &str = "Luckyserval/LuckyGamingHub";
const ARCHIVO: &str = "LuckyHub.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Límite de lo que se baja.
const MAXIMO: usize = 80 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Nueva {
    pub version: String,
    pub notas: String,
    url: String,
    huella: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Estado {
    #[default]
    Nada,
    Buscando,
    AlDia,
    /// Todavía no hay ninguna versión publicada.
    SinVersiones,
    Hay(Nueva),
    Bajando(u8),
    /// El programa ya está cambiado: falta volver a abrirlo.
    Lista,
    Falla(String),
}

#[derive(Deserialize)]
struct Version {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<Parte>,
}

#[derive(Deserialize)]
struct Parte {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let mut p = v.trim().trim_start_matches(['v', 'V']).split('.').map(|n| n.parse().ok());
    let r = [p.next()??, p.next()??, p.next()??];
    p.next().is_none().then_some(r)
}

/// `None` si lo publicado no es más nuevo.
fn comparar(json: &[u8], actual: &str) -> Result<Option<Nueva>, String> {
    let v: Version = serde_json::from_slice(json).map_err(|_| "GitHub contestó algo inesperado")?;
    let publicada = numeros(&v.tag_name).ok_or("La versión publicada tiene un número inválido")?;
    if Some(publicada) <= numeros(actual) {
        return Ok(None);
    }
    let p = v.assets.into_iter().find(|a| a.name == ARCHIVO).ok_or("La versión nueva todavía no tiene el programa")?;
    let huella = p.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).filter(|h| h.len() == 64).ok_or("La versión nueva no tiene huella para comprobarla")?.to_lowercase();
    if !p.browser_download_url.starts_with(&format!("https://github.com/{REPO}/releases/download/")) {
        return Err("La descarga apunta a otro sitio y no se va a usar".into());
    }
    Ok(Some(Nueva { version: v.tag_name.trim_start_matches(['v', 'V']).into(), notas: v.body.unwrap_or_default(), url: p.browser_download_url, huella }))
}

struct Conexion(*mut core::ffi::c_void);

impl Drop for Conexion {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn abierta(h: *mut core::ffi::c_void) -> Result<Conexion, String> {
    if h.is_null() { Err(sin_red()) } else { Ok(Conexion(h)) }
}

fn sin_red() -> String {
    "No se pudo conectar con GitHub. Revisa tu conexión".into()
}

/// Código de respuesta y contenido.
fn bajar(url: &str, mut avance: impl FnMut(u8)) -> Result<(u32, Vec<u8>), String> {
    let (sitio, ruta) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("Dirección inválida")?;
    unsafe {
        let s = abierta(WinHttpOpen(&HSTRING::from(crate::tema::NOMBRE), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        let _ = WinHttpSetTimeouts(s.0, 8000, 8000, 15000, 30000);
        let c = abierta(WinHttpConnect(s.0, &HSTRING::from(sitio), 443, 0))?;
        let r = abierta(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{ruta}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(|_| sin_red())?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|_| sin_red())?;
        let numero = |que: u32| {
            let (mut v, mut n) = (0u32, 4u32);
            WinHttpQueryHeaders(r.0, que | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut v as *mut _ as _), &mut n, std::ptr::null_mut()).ok().map(|_| v)
        };
        let codigo = numero(WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
        let total = numero(WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0) as usize;
        let (mut todo, mut b) = (Vec::new(), vec![0u8; 64 << 10]);
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).map_err(|_| sin_red())?;
            if n == 0 {
                break;
            }
            todo.extend_from_slice(&b[..n as usize]);
            if todo.len() > MAXIMO {
                return Err("La descarga es demasiado grande".into());
            }
            if total > 0 {
                avance((todo.len() * 100 / total).min(100) as u8);
            }
        }
        if total > 0 && todo.len() != total {
            return Err("La descarga se cortó".into());
        }
        Ok((codigo, todo))
    }
}

fn huella(d: &[u8]) -> Result<String, String> {
    let mut h = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut h) }.ok().map_err(|e| e.message())?;
    Ok(h.iter().map(|b| format!("{b:02x}")).collect())
}

/// Comprueba lo bajado y lo pone en el lugar de `exe`. El anterior queda al lado hasta reabrir.
fn instalar(exe: &Path, datos: &[u8], esperada: &str) -> Result<(), String> {
    if huella(datos)? != esperada || !datos.starts_with(b"MZ") {
        return Err("La descarga no coincide con lo publicado y se descartó".into());
    }
    let falla = |e: std::io::Error| format!("No se pudo reemplazar el programa: {e}");
    let nuevo = exe.with_extension("nuevo");
    std::fs::write(&nuevo, datos).map_err(falla)?;
    let viejo = exe.with_extension("anterior");
    let _ = std::fs::remove_file(&viejo);
    std::fs::rename(exe, &viejo).map_err(falla)?;
    std::fs::rename(&nuevo, exe).map_err(|e| {
        let _ = std::fs::rename(&viejo, exe);
        falla(e)
    })
}

/// Borra el programa anterior que dejó una actualización.
pub fn limpiar() {
    if let Ok(e) = std::env::current_exe() {
        for x in ["anterior", "nuevo"] {
            let _ = std::fs::remove_file(e.with_extension(x));
        }
    }
}

#[derive(Clone)]
pub struct Control {
    pub estado: Arc<Mutex<Estado>>,
}

impl Control {
    pub fn nuevo(e: Estado) -> Self {
        Self { estado: Arc::new(Mutex::new(e)) }
    }

    fn poner(&self, e: Estado, avisar: &impl Fn()) {
        *self.estado.lock().unwrap() = e;
        avisar();
    }

    pub fn buscar(&self, avisar: impl Fn() + Send + 'static) {
        let c = self.clone();
        {
            let mut e = c.estado.lock().unwrap();
            if matches!(*e, Estado::Buscando | Estado::Bajando(_) | Estado::Lista) {
                return;
            }
            *e = Estado::Buscando;
        }
        std::thread::spawn(move || {
            let r = match bajar(&format!("https://api.github.com/repos/{REPO}/releases/latest"), |_| {}) {
                Ok((200, d)) => match comparar(&d, VERSION) {
                    Ok(Some(n)) => Estado::Hay(n),
                    Ok(None) => Estado::AlDia,
                    Err(e) => Estado::Falla(e),
                },
                Ok((404, _)) => Estado::SinVersiones,
                Ok((403 | 429, _)) => Estado::Falla("GitHub pidió esperar un rato antes de volver a buscar".into()),
                Ok((n, _)) => Estado::Falla(format!("GitHub contestó con el error {n}")),
                Err(e) => Estado::Falla(e),
            };
            c.poner(r, &avisar);
        });
    }

    pub fn instalar(&self, n: Nueva, avisar: impl Fn() + Send + 'static) {
        let c = self.clone();
        *c.estado.lock().unwrap() = Estado::Bajando(0);
        std::thread::spawn(move || {
            let r = (|| {
                let (codigo, d) = bajar(&n.url, |p| c.poner(Estado::Bajando(p), &avisar))?;
                if codigo != 200 {
                    return Err(format!("La descarga falló con el error {codigo}"));
                }
                let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                instalar(&exe, &d, &n.huella)
            })();
            c.poner(r.map_or_else(Estado::Falla, |_| Estado::Lista), &avisar);
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn json(v: &str, url: &str, digest: &str) -> Vec<u8> {
        format!(r#"{{"tag_name":"{v}","body":null,"assets":[{{"name":"{ARCHIVO}","browser_download_url":"{url}","digest":{digest}}}]}}"#).into_bytes()
    }

    #[test]
    fn versiones() {
        let bueno = format!("https://github.com/{REPO}/releases/download/v1.10.0/{ARCHIVO}");
        let h = format!("\"sha256:{}\"", "A".repeat(64));
        assert_eq!(comparar(&json("v1.10.0", &bueno, &h), "1.9.0").unwrap().unwrap().huella, "a".repeat(64));
        assert_eq!(comparar(&json("v1.10.0", &bueno, &h), "1.10.0"), Ok(None));
        assert_eq!(comparar(&json("v1.9.9", &bueno, &h), "1.10.0"), Ok(None));
        assert!(comparar(&json("v2.0.0", "https://otro.sitio/x.exe", &h), "1.0.0").is_err());
        assert!(comparar(&json("v2.0.0", &bueno, "null"), "1.0.0").is_err());
        assert!(comparar(&json("ultima", &bueno, &h), "1.0.0").is_err());
        assert!(numeros(VERSION).is_some());
    }

    #[test]
    fn reemplazo_comprobado() {
        let d = std::env::current_exe().unwrap().with_file_name("prueba-actualizar");
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("app.exe");
        std::fs::write(&exe, b"viejo").unwrap();
        assert!(instalar(&exe, b"MZ malo", &huella(b"MZ otro").unwrap()).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"viejo");
        instalar(&exe, b"MZ nuevo", &huella(b"MZ nuevo").unwrap()).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZ nuevo");
        assert_eq!(std::fs::read(exe.with_extension("anterior")).unwrap(), b"viejo");
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(huella(b"").unwrap()[..8], *"e3b0c442");
    }

    /// Descarga pública de verdad, con redirección, comprobada contra la huella que da GitHub.
    #[test]
    #[ignore]
    fn descarga_real() {
        let (c, d) = bajar("https://api.github.com/repos/BurntSushi/ripgrep/releases/latest", |_| {}).unwrap();
        assert_eq!(c, 200);
        let v: Version = serde_json::from_slice(&d).unwrap();
        let p = v.assets.iter().find(|a| a.name.ends_with("windows-msvc.zip") && a.digest.is_some()).unwrap();
        let mut avances = 0;
        let (c, d) = bajar(&p.browser_download_url, |_| avances += 1).unwrap();
        assert_eq!((c, format!("sha256:{}", huella(&d).unwrap())), (200, p.digest.clone().unwrap()));
        assert!(avances > 1);
        assert_eq!(bajar("https://api.github.com/repos/BurntSushi/no-existe-esto/releases/latest", |_| {}).unwrap().0, 404);
    }

    /// Lo publicado de verdad: una versión anterior lo encuentra, lo baja, lo comprueba y se reemplaza.
    #[test]
    #[ignore]
    fn publicada() {
        let (c, d) = bajar(&format!("https://api.github.com/repos/{REPO}/releases/latest"), |_| {}).unwrap();
        assert_eq!(c, 200);
        let n = comparar(&d, "0.0.1").unwrap().expect("hay una versión publicada");
        let (c, d) = bajar(&n.url, |_| {}).unwrap();
        assert_eq!(c, 200);
        let carpeta = std::env::current_exe().unwrap().with_file_name("prueba-publicada");
        std::fs::create_dir_all(&carpeta).unwrap();
        let exe = carpeta.join("app.exe");
        std::fs::write(&exe, b"viejo").unwrap();
        instalar(&exe, &d, &n.huella).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), d);
        std::fs::remove_dir_all(&carpeta).unwrap();
    }
}
