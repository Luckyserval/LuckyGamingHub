//! Mouses y teclados Razer por USB, sin Synapse: batería, DPI, frecuencia y luces.
//!
//! El formato de los mensajes y los modelos salen de la documentación del proyecto OpenRazer
//! (https://openrazer.github.io). El código es propio. Solo se le habla a modelos de la tabla.

mod modelos;

use crate::aparatos::Aparatos;
use hidapi::{HidApi, HidDevice};
use modelos::{RATONES, TECLADOS};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RAZER: u16 = 0x1532;
const CADA: Duration = Duration::from_secs(30);

/// Los `id` son la marca que cada modelo espera en el mensaje para cada función.
pub struct Raton {
    pid: u16,
    nombre: &'static str,
    leer: u8,
    escribir: u8,
    /// El DPI se lee del valor guardado y no del activo.
    guardado: bool,
    hz: u8,
    hz_escribir: u8,
    /// Admite hasta 8000 Hz, con otro mensaje.
    rapido: bool,
    /// Marca del segundo envío que piden algunos modelos rápidos; 0 si no hace falta.
    segundo: u8,
    bateria: Option<u8>,
    carga: Option<u8>,
    interfaz: i32,
    espera: u64,
    dpi_max: u16,
}

pub struct Teclado {
    pid: u16,
    nombre: &'static str,
    id: u8,
    luz: Luz,
    bateria: Option<u8>,
    interfaz: i32,
    espera: u64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Luz {
    No,
    Estandar,
    Extendida,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Efecto {
    Apagado,
    Fijo([u8; 3]),
    Espectro,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EstadoRaton {
    pub nombre: String,
    pub bateria: Option<(u8, bool)>,
    pub dpi: u16,
    pub dpi_max: u16,
    pub hz: u16,
    pub hzs: &'static [u16],
}

#[derive(Clone, Debug, PartialEq)]
pub struct EstadoTeclado {
    pub nombre: String,
    pub bateria: Option<u8>,
    /// De 0 a 255. `None` si no se sabe manejar la luz de este modelo.
    pub brillo: Option<u8>,
}

#[derive(Default)]
pub struct Vista {
    pub raton: Option<EstadoRaton>,
    pub teclado: Option<EstadoTeclado>,
    /// Hay un aparato, pero no contesta: apagado, dormido o en uso por Synapse.
    pub mudo: Option<String>,
    pub error: Option<String>,
}

pub enum Orden {
    Dpi(u16),
    Hz(u16),
    Brillo(u8),
    Efecto(Efecto),
    Salir,
}

const HZS: &[u16] = &[125, 500, 1000];
const HZS_RAPIDO: &[u16] = &[125, 500, 1000, 2000, 4000, 8000];

/// Mensaje de 90 bytes precedido por el número de informe, que es 0.
fn mensaje(id: u8, clase: u8, orden: u8, largo: u8, args: &[u8]) -> [u8; 91] {
    let mut m = [0; 91];
    m[2] = id;
    m[6] = largo;
    m[7] = clase;
    m[8] = orden;
    m[9..9 + args.len()].copy_from_slice(args);
    m[89] = m[3..89].iter().fold(0, |a, b| a ^ b);
    m
}

enum Fallo {
    /// No contesta.
    Mudo,
    No(&'static str),
}

struct Enlace {
    d: HidDevice,
    espera: Duration,
}

impl Enlace {
    fn pedir(&self, id: u8, clase: u8, orden: u8, largo: u8, args: &[u8]) -> Result<[u8; 80], Fallo> {
        let m = mensaje(id, clase, orden, largo, args);
        for _ in 0..4 {
            self.d.send_feature_report(&m).map_err(|_| Fallo::Mudo)?;
            let mut r = [0; 91];
            // «Ocupado» se resuelve volviendo a leer, no a mandar.
            for _ in 0..5 {
                std::thread::sleep(self.espera);
                r = [0; 91];
                self.d.get_feature_report(&mut r).map_err(|_| Fallo::Mudo)?;
                if r[1] > 1 {
                    break;
                }
            }
            // La respuesta tiene que ser a este pedido: otro programa puede estar hablando.
            if r[7] != clase || r[8] != orden {
                continue;
            }
            match r[1] {
                2 => return Ok(r[9..89].try_into().unwrap()),
                3 => return Err(Fallo::No("Rechazó el cambio")),
                5 => return Err(Fallo::No("No admite esta función")),
                _ => {}
            }
        }
        Err(Fallo::Mudo)
    }
}

/// Windows separa cada interfaz en varias partes; sirve la que contesta a una lectura.
fn enlazar(api: &HidApi, pid: u16, interfaz: i32, espera: u64, probar: impl Fn(&Enlace) -> bool) -> Option<Enlace> {
    api.device_list()
        .filter(|d| d.vendor_id() == RAZER && d.product_id() == pid && d.interface_number() == interfaz)
        .filter_map(|d| d.open_device(api).ok())
        .map(|d| Enlace { d, espera: Duration::from_millis(espera) })
        .find(probar)
}

fn hz_de(v: u8, rapido: bool) -> u16 {
    match (rapido, v) {
        (_, 0) => 0,
        (true, v) => 8000 / v as u16,
        (false, v) => 1000 / v as u16,
    }
}

impl Raton {
    fn leer_dpi(&self, e: &Enlace) -> Result<u16, Fallo> {
        let r = e.pedir(self.leer, 4, 0x85, 7, &[self.guardado as u8])?;
        Ok(u16::from_be_bytes([r[1], r[2]]))
    }

    fn leer_hz(&self, e: &Enlace) -> Result<u16, Fallo> {
        Ok(if self.rapido { hz_de(e.pedir(self.hz, 0, 0xC0, 1, &[])?[1], true) } else { hz_de(e.pedir(self.hz, 0, 0x85, 1, &[])?[0], false) })
    }

    fn estado(&self, e: &Enlace) -> Result<EstadoRaton, Fallo> {
        let dpi = self.leer_dpi(e)?;
        let nivel = self.bateria.and_then(|id| e.pedir(id, 7, 0x80, 2, &[]).ok()).map(|r| (r[1] as u16 * 100 / 255) as u8);
        let carga = self.carga.and_then(|id| e.pedir(id, 7, 0x84, 2, &[]).ok()).is_some_and(|r| r[1] == 1);
        Ok(EstadoRaton {
            nombre: format!("Razer {}", self.nombre),
            // Cero sin cargar es la respuesta de un receptor que perdió al mouse.
            bateria: nivel.filter(|n| *n > 0 || carga).map(|n| (n, carga)),
            dpi,
            dpi_max: self.dpi_max,
            hz: self.leer_hz(e)?,
            hzs: if self.rapido { HZS_RAPIDO } else { HZS },
        })
    }

    fn poner_dpi(&self, e: &Enlace, dpi: u16) -> Result<(), Fallo> {
        let [a, b] = dpi.clamp(100, self.dpi_max).to_be_bytes();
        e.pedir(self.escribir, 4, 5, 7, &[1, a, b, a, b, 0, 0]).map(drop)
    }

    fn poner_hz(&self, e: &Enlace, hz: u16) -> Result<(), Fallo> {
        if !self.rapido {
            return e.pedir(self.hz_escribir, 0, 5, 1, &[(1000 / hz) as u8]).map(drop);
        }
        let v = (8000 / hz) as u8;
        e.pedir(self.hz_escribir, 0, 0x40, 2, &[0, v])?;
        if self.segundo != 0 {
            e.pedir(self.segundo, 0, 0x40, 2, &[1, v])?;
        }
        Ok(())
    }
}

/// Luz principal del teclado.
const FONDO: u8 = 5;

impl Teclado {
    fn leer_brillo(&self, e: &Enlace) -> Result<Option<u8>, Fallo> {
        let clase = match self.luz {
            Luz::No => return Ok(None),
            Luz::Estandar => (3, 0x83),
            Luz::Extendida => (0x0F, 0x84),
        };
        Ok(Some(e.pedir(self.id, clase.0, clase.1, 3, &[1, FONDO])?[2]))
    }

    fn estado(&self, e: Option<&Enlace>) -> Result<EstadoTeclado, Fallo> {
        let brillo = e.map_or(Ok(None), |e| self.leer_brillo(e))?;
        let bateria = e.zip(self.bateria).and_then(|(e, id)| e.pedir(id, 7, 0x80, 2, &[]).ok()).map(|r| (r[1] as u16 * 100 / 255) as u8);
        Ok(EstadoTeclado { nombre: format!("Razer {}", self.nombre), bateria: bateria.filter(|b| *b > 0), brillo })
    }

    fn poner(&self, e: &Enlace, o: &Orden) -> Result<(), Fallo> {
        let (clase, orden, args): (u8, u8, Vec<u8>) = match (self.luz, o) {
            (Luz::Estandar, Orden::Brillo(b)) => (3, 3, vec![1, FONDO, *b]),
            (Luz::Extendida, Orden::Brillo(b)) => (0x0F, 4, vec![1, FONDO, *b]),
            (Luz::Estandar, Orden::Efecto(f)) => (3, 0x0A, match f {
                Efecto::Apagado => vec![0],
                Efecto::Fijo([r, g, b]) => vec![6, *r, *g, *b],
                Efecto::Espectro => vec![4],
            }),
            (Luz::Extendida, Orden::Efecto(f)) => (0x0F, 2, match f {
                Efecto::Apagado => vec![1, FONDO, 0, 0, 0, 0],
                Efecto::Fijo([r, g, b]) => vec![1, FONDO, 1, 0, 0, 1, *r, *g, *b],
                Efecto::Espectro => vec![1, FONDO, 3, 0, 0, 0],
            }),
            _ => return Err(Fallo::No("No admite esta función")),
        };
        e.pedir(self.id, clase, orden, args.len() as u8, &args).map(drop)
    }
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
    hilo: Option<std::thread::JoinHandle<()>>,
}

impl Control {
    pub fn iniciar(avisar: impl Fn() + Send + 'static) -> Self {
        let vista = Arc::new(Mutex::new(Vista::default()));
        let (tx, rx) = channel();
        let v = vista.clone();
        Self { vista, tx, hilo: Some(std::thread::spawn(move || trabajar(rx, v, avisar))) }
    }

    /// Aparatos ficticios, para revisar la interfaz.
    pub fn simulado(con_aparatos: bool) -> Self {
        let mut v = Vista::default();
        if con_aparatos {
            v.raton = Some(EstadoRaton { nombre: "Razer DeathAdder V3 Pro (Wireless)".into(), bateria: Some((64, false)), dpi: 1600, dpi_max: 30_000, hz: 1000, hzs: HZS_RAPIDO });
            v.teclado = Some(EstadoTeclado { nombre: "Razer BlackWidow V3".into(), bateria: None, brillo: Some(180) });
        }
        Self { vista: Arc::new(Mutex::new(v)), tx: channel().0, hilo: None }
    }

    pub fn enviar(&self, o: Orden) {
        let _ = self.tx.send(o);
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.enviar(Orden::Salir);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

fn trabajar(rx: Receiver<Orden>, vista: Arc<Mutex<Vista>>, avisar: impl Fn()) {
    let mut aparatos = Aparatos::nuevo().ok();
    let mut primera = true;
    loop {
        let orden = match rx.recv_timeout(if primera { Duration::ZERO } else { CADA }) {
            Ok(Orden::Salir) | Err(RecvTimeoutError::Disconnected) => return,
            Ok(o) => Some(o),
            Err(RecvTimeoutError::Timeout) => None,
        };
        primera = false;
        let Some(aparatos) = &mut aparatos else { continue };
        let _ = aparatos.renovar();
        let api = &aparatos.api;
        let hay = |pid| api.device_list().any(|d| d.vendor_id() == RAZER && d.product_id() == pid);
        let mut nueva = Vista::default();
        let mut anotar = |r: Result<(), Fallo>| match r {
            Ok(()) => {}
            Err(Fallo::No(t)) => nueva.error = Some(t.into()),
            Err(Fallo::Mudo) => nueva.error = Some("El aparato no contestó. Muévelo para despertarlo y prueba otra vez".into()),
        };
        let mut raton = None;
        let mut mudo = None;
        for m in RATONES.iter().filter(|m| hay(m.pid)) {
            let Some(e) = enlazar(api, m.pid, m.interfaz, m.espera, |e| m.leer_dpi(e).is_ok()) else {
                mudo = Some(format!("Razer {}", m.nombre));
                continue;
            };
            match orden {
                Some(Orden::Dpi(v)) => anotar(m.poner_dpi(&e, v)),
                Some(Orden::Hz(v)) => anotar(m.poner_hz(&e, v)),
                _ => {}
            }
            raton = m.estado(&e).ok();
            break;
        }
        let mut teclado = None;
        for t in TECLADOS.iter().filter(|t| hay(t.pid)) {
            // Sin función conocida no se le manda nada: solo se muestra el nombre.
            let sirve = t.luz != Luz::No || t.bateria.is_some();
            let e = sirve.then(|| enlazar(api, t.pid, t.interfaz, t.espera, |e| match t.luz {
                Luz::No => t.bateria.is_some_and(|id| e.pedir(id, 7, 0x80, 2, &[]).is_ok()),
                _ => t.leer_brillo(e).is_ok(),
            })).flatten();
            if let (Some(e), Some(o @ (Orden::Brillo(_) | Orden::Efecto(_)))) = (&e, &orden) {
                anotar(t.poner(e, o));
            }
            teclado = t.estado(e.as_ref()).ok();
            break;
        }
        (nueva.raton, nueva.teclado) = (raton, teclado);
        nueva.mudo = mudo.filter(|_| nueva.raton.is_none());
        *vista.lock().unwrap() = nueva;
        avisar();
    }
}

pub fn es_raton(vid: u16, pid: u16) -> bool {
    vid == RAZER && (RATONES.iter().any(|m| m.pid == pid) || pid < 0x0100)
}

pub fn nombre_teclado(pid: u16) -> Option<String> {
    TECLADOS.iter().find(|t| t.pid == pid).map(|t| format!("Razer {}", t.nombre))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mensajes_documentados() {
        // Ejemplo de OpenRazer: brillo 0xB7 en la luz 4, clase 0F, orden 04.
        let m = mensaje(0x3F, 0x0F, 4, 3, &[1, 4, 0xB7]);
        assert_eq!(m[..12], [0, 0, 0x3F, 0, 0, 0, 3, 0x0F, 4, 1, 4, 0xB7]);
        assert_eq!(m[89], 3 ^ 0x0F ^ 4 ^ 1 ^ 4 ^ 0xB7);
        assert_eq!((m.len(), m[90]), (91, 0));
    }

    #[test]
    fn frecuencias() {
        assert_eq!([1, 2, 8].map(|v| hz_de(v, false)), [1000, 500, 125]);
        assert_eq!([1, 2, 4, 8, 0x10, 0x40].map(|v| hz_de(v, true)), [8000, 4000, 2000, 1000, 500, 125]);
        assert_eq!(hz_de(0, true), 0);
    }

    #[test]
    fn tabla_sin_repetidos() {
        let mut p: Vec<u16> = RATONES.iter().map(|m| m.pid).chain(TECLADOS.iter().map(|t| t.pid)).collect();
        // La cámara Kiyo tiene el mismo fabricante y no debe estar.
        assert!(!p.contains(&0x0E03));
        let n = p.len();
        p.sort();
        p.dedup();
        assert_eq!(p.len(), n);
        assert!(RATONES.iter().all(|m| m.dpi_max >= 1800 && m.leer != 0));
    }
}
