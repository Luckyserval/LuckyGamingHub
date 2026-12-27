//! Volantes, pedales y cambios de cualquier marca: se leen con el formato estándar de Windows
//! (HID), que cada aparato describe por su cuenta.
//!
//! Solo a los Logitech conocidos se les escribe algo: giro, centrado y fuerza. Datos del núcleo
//! de Linux (hid-lg4ff y hid-logitech-hidpp) y de linux-steering-wheels; el código es propio.

use crate::aparatos::Aparatos;
use crate::prueba_volante::{Fase, Prueba};
use hidapi::{DeviceInfo, HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::*;
use windows::core::HSTRING;

const LOGITECH: u16 = 0x046D;

/// Lo último que se le dijo a los volantes y lo que contestaron, para el informe. No guarda rutas ni números de serie.
static REGISTRO: LazyLock<(Instant, Mutex<VecDeque<String>>)> = LazyLock::new(|| (Instant::now(), Mutex::default()));

fn registrar(t: &str) {
    let mut l = REGISTRO.1.lock().unwrap();
    if l.len() >= 80 {
        l.pop_front();
    }
    l.push_back(format!("[{:.2} s] {t}", REGISTRO.0.elapsed().as_secs_f32()));
}

pub fn registro() -> Vec<String> {
    REGISTRO.1.lock().unwrap().iter().cloned().collect()
}

/// Bytes en hexadecimal, sin los ceros del final.
fn hexa(b: &[u8]) -> String {
    let n = b.iter().rposition(|x| *x != 0).map_or(1, |n| n + 1).max(4).min(b.len());
    b[..n].iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

/// Programas de Logitech abiertos: pueden estar usando el volante o pisando sus ajustes.
fn programas_logitech() -> String {
    use std::os::windows::process::CommandExt;
    const SIN_VENTANA: u32 = 0x0800_0000;
    let Ok(o) = std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).creation_flags(SIN_VENTANA).output() else { return "no se pudo saber".into() };
    let t = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let mut l: Vec<_> = t.lines().filter_map(|l| l.split('"').nth(1)).filter(|n| ["lghub", "lcore", "logi"].iter().any(|p| n.starts_with(p))).collect();
    l.sort();
    l.dedup();
    if l.is_empty() { "ninguno".into() } else { l.join(", ") }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tipo {
    Volante,
    Pedales,
    Cambios,
    /// Otro control de juego: se muestra aparte, por si es un volante que no se reconoció.
    Otro,
}

/// Qué se le puede cambiar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ajuste {
    No,
    /// Logitech anteriores: solo centrado.
    Centrado,
    /// G25, G27, G29, Driving Force GT y G923 de PlayStation: giro y centrado.
    Giro,
    /// G920 y G923 de Xbox: giro y fuerza, que además se pueden leer.
    Hidpp,
}

const NOMBRES: &[(u16, u16, &str)] = &[
    (LOGITECH, 0xC24F, "G29"),
    (LOGITECH, 0xC262, "G920"),
    (LOGITECH, 0xC266, "G923 (PlayStation)"),
    (LOGITECH, 0xC267, "G923 (modo PlayStation)"),
    (LOGITECH, 0xC26D, "G923 (modo Xbox)"),
    (LOGITECH, 0xC26E, "G923 (Xbox)"),
    (LOGITECH, 0xC268, "G PRO (PlayStation)"),
    (LOGITECH, 0xC272, "G PRO (Xbox)"),
    (LOGITECH, 0xC299, "G25"),
    (LOGITECH, 0xC29B, "G27"),
    (LOGITECH, 0xC29A, "Driving Force GT"),
    (LOGITECH, 0xC298, "Driving Force Pro"),
    (LOGITECH, 0xC294, "Driving Force (o volante en modo compatible)"),
    (LOGITECH, 0xC295, "MOMO"),
    (LOGITECH, 0xCA03, "MOMO Racing"),
    (LOGITECH, 0xCA04, "Formula Vibration"),
    (LOGITECH, 0xC29C, "Speed Force Wireless"),
    (LOGITECH, 0xC291, "WingMan Formula Force"),
    (LOGITECH, 0xC293, "WingMan Formula Force GP"),
    (LOGITECH, 0xC20E, "WingMan Formula GP"),
    (0x044F, 0xB677, "T150"),
    (0x044F, 0xB696, "T248"),
    (0x044F, 0xB66D, "T300RS (PS4)"),
    (0x044F, 0xB66E, "T300RS"),
    (0x044F, 0xB66F, "T300RS (avanzado)"),
    (0x044F, 0xB65E, "T500RS"),
    (0x044F, 0xB668, "T80"),
    (0x044F, 0xB66A, "T80"),
    (0x044F, 0xB67F, "TMX"),
    (0x044F, 0xB664, "TX"),
    (0x044F, 0xB669, "TX"),
    (0x044F, 0xB692, "TS-XW"),
    (0x044F, 0xB689, "TS-PC Racer"),
    (0x044F, 0xB605, "Nascar Pro FF2"),
    (0x044F, 0xB651, "FGT Rumble Force"),
    (0x044F, 0xB653, "RGT FF Clutch"),
    (0x044F, 0xB654, "FGT Force Feedback"),
    (0x044F, 0xB65A, "F430 Force Feedback"),
    (0x0EB7, 0x0E03, "CSL Elite"),
    (0x0EB7, 0x0005, "CSL Elite (PS4)"),
    (0x0EB7, 0x0020, "CSL DD / DD Pro / ClubSport DD"),
    (0x0EB7, 0x0001, "ClubSport V2"),
    (0x0EB7, 0x0004, "ClubSport V2.5"),
    (0x0EB7, 0x0006, "Podium DD1"),
    (0x0EB7, 0x0007, "Podium DD2"),
    (0x0EB7, 0x0011, "CSR Elite"),
    (0x346E, 0x0005, "R3"),
    (0x346E, 0x0004, "R5"),
    (0x346E, 0x0002, "R9"),
    (0x346E, 0x0006, "R12"),
    (0x346E, 0x0000, "R16 / R21"),
    (0x2433, 0xF300, "Invicta"),
    (0x2433, 0xF301, "Forte"),
    (0x2433, 0xF303, "La Prima"),
    (0x2433, 0xF306, "Tony Kanaan"),
    (0x3416, 0x0301, "C5"),
    (0x3416, 0x0302, "C12"),
    (0x11FF, 0x3245, "V10"),
    (0x11FF, 0x1212, "V12"),
    (0x11FF, 0x1112, "V12 Lite"),
    (0x11FF, 0x1211, "V12 Lite"),
    (0x36E6, 0x400F, "VD6"),
    (0x0483, 0x0522, "Simagic Alpha / M10"),
    (0x3670, 0x0500, "EVO Sport"),
    (0x3670, 0x0501, "EVO"),
    (0x3670, 0x0502, "EVO Pro"),
    (0x16D0, 0x0D5A, "Simucube 1"),
    (0x16D0, 0x0D61, "Simucube 2 Sport"),
    (0x16D0, 0x0D60, "Simucube 2 Pro"),
    (0x16D0, 0x0D5F, "Simucube 2 Ultimate"),
    (0x1FC9, 0x804C, "AccuForce Pro"),
    (0x10F5, 0x7077, "VelocityOne Race"),
    (0x0483, 0xA355, "VRS DirectForce Pro"),
    (0x1209, 0xFFB0, "OpenFFBoard"),
    (0x24C6, 0x5B00, "Thrustmaster Ferrari 458"),
    (0x06F8, 0x0004, "Hercules Force Feedback Racing"),
    (0x2F24, 0x010D, "FlashFire 900R"),
];

/// Marcas dedicadas a la conducción: lo que no se reconozca por nombre es un volante.
const DE_VOLANTES: &[(u16, &str)] = &[(0x0EB7, "Fanatec"), (0x346E, "Moza"), (0x2433, "Asetek"), (0x3416, "Cammus"), (0x36E6, "PXN"), (0x3670, "Simagic")];
const OTRAS_MARCAS: &[(u16, &str)] = &[(LOGITECH, "Logitech"), (0x044F, "Thrustmaster"), (0x11FF, "PXN"), (0x10F5, "Turtle Beach"), (0x0F0D, "HORI")];

fn marca(vid: u16) -> Option<&'static str> {
    DE_VOLANTES.iter().chain(OTRAS_MARCAS).find(|m| m.0 == vid).map(|m| m.1)
}

/// Tipo y nombre para mostrar.
fn reconocer(vid: u16, pid: u16, producto: &str) -> (Tipo, String) {
    let conocido = NOMBRES.iter().find(|n| n.0 == vid && n.1 == pid).map(|n| n.2);
    let bajo = producto.to_lowercase();
    let dice = |l: &[&str]| l.iter().any(|p| bajo.contains(p));
    let tipo = if conocido.is_some() {
        Tipo::Volante
    } else if dice(&["pedal", "t-lcm", "t3pa", "heusinkveld", "sim brake"]) {
        Tipo::Pedales
    } else if dice(&["shifter", "handbrake", "hand brake", "th8", "tss", "gearbox", "sequential", "palanca"]) {
        Tipo::Cambios
    } else if dice(&["wheel", "racing", "volante", "driving force", "simucube", "steering", "wheelbase"]) || DE_VOLANTES.iter().any(|m| m.0 == vid) {
        Tipo::Volante
    } else {
        Tipo::Otro
    };
    let n = conocido.unwrap_or(if producto.is_empty() { "Control de juego" } else { producto });
    let n = match marca(vid) {
        Some(m) if !n.to_lowercase().contains(&m.to_lowercase()) => format!("{m} {n}"),
        _ => n.to_string(),
    };
    (tipo, n)
}

fn ajuste(vid: u16, pid: u16) -> Ajuste {
    match (vid, pid) {
        (LOGITECH, 0xC24F | 0xC266 | 0xC299 | 0xC29A | 0xC29B) => Ajuste::Giro,
        (LOGITECH, 0xC262 | 0xC26E) => Ajuste::Hidpp,
        (LOGITECH, 0xC293 | 0xC294 | 0xC295 | 0xC298 | 0xCA03) => Ajuste::Centrado,
        _ => Ajuste::No,
    }
}

/// Eje: página y uso HID.
pub type Eje = u32;
pub const EJE_X: Eje = 0x1_0030;

pub fn nombre_eje(e: Eje) -> String {
    match e {
        0x1_0030 => "Eje X",
        0x1_0031 => "Eje Y",
        0x1_0032 => "Eje Z",
        0x1_0033 => "Giro X",
        0x1_0034 => "Giro Y",
        0x1_0035 => "Giro Z",
        0x1_0036 => "Deslizador",
        0x1_0037 => "Dial",
        0x1_0038 => "Rueda",
        0x2_00BB => "Acelerador",
        0x2_00C4 => "Acelerador",
        0x2_00C5 => "Freno",
        0x2_00C6 => "Embrague",
        0x2_00C8 => "Volante",
        _ => return format!("Eje {e:x}"),
    }
    .into()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Pedal {
    Acelerador,
    Freno,
    Embrague,
    FrenoDeMano,
}

pub const PEDALES: [(Pedal, &str); 4] = [(Pedal::Acelerador, "Acelerador"), (Pedal::Freno, "Freno"), (Pedal::Embrague, "Embrague"), (Pedal::FrenoDeMano, "Freno de mano")];

pub const MARCHAS: [(u8, &str); 10] = [(0, "R"), (1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5"), (6, "6"), (7, "7"), (8, "−"), (9, "+")];

pub fn nombre_marcha(m: u8) -> &'static str {
    MARCHAS.iter().find(|x| x.0 == m).map_or("?", |x| x.1)
}

/// Un pedal aprendido: su eje y los valores suelto y a fondo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recorrido {
    pub eje: Eje,
    pub suelto: f32,
    pub fondo: f32,
}

/// Lo que no cuenta en cada punta del recorrido: el resorte y el sensor no vuelven siempre al mismo valor.
const MARGEN_SUELTO: f32 = 0.06;
const MARGEN_FONDO: f32 = 0.02;

impl Recorrido {
    pub fn valor(&self, v: f32) -> f32 {
        let d = self.fondo - self.suelto;
        if d.abs() < 0.01 { 0.0 } else { (((v - self.suelto) / d - MARGEN_SUELTO) / (1.0 - MARGEN_SUELTO - MARGEN_FONDO)).clamp(0.0, 1.0) }
    }
}

/// Lo que se aprendió y eligió para un aparato.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Aprendido {
    pub pedales: BTreeMap<Pedal, Recorrido>,
    /// Marcha (0 es reversa) y su botón.
    pub marchas: BTreeMap<u8, u16>,
    pub giro: Option<u16>,
    pub centrado: Option<u8>,
    pub amortiguacion: Option<u8>,
    pub friccion: Option<u8>,
}

impl Aprendido {
    pub fn pedal(&self, p: Pedal, ejes: &[(Eje, f32)]) -> Option<f32> {
        let r = self.recorrido(p, ejes)?;
        ejes.iter().find(|e| e.0 == r.eje).map(|e| r.valor(e.1))
    }

    pub fn recorrido(&self, p: Pedal, ejes: &[(Eje, f32)]) -> Option<Recorrido> {
        if let Some(r) = self.pedales.get(&p) {
            return Some(*r);
        }
        // Algunos aparatos dicen por sí mismos qué pedal es cada eje.
        let propios: &[Eje] = match p {
            Pedal::Acelerador => &[0x2_00C4, 0x2_00BB],
            Pedal::Freno => &[0x2_00C5],
            Pedal::Embrague => &[0x2_00C6],
            Pedal::FrenoDeMano => &[],
        };
        ejes.iter().find(|e| propios.contains(&e.0)).map(|e| Recorrido { eje: e.0, suelto: 0.0, fondo: 1.0 })
    }
}

impl Aprendido {
    /// Un pedal no puede estar más suelto que suelto: si pasa por mucho, se lo identificó a medio pisar.
    /// Un desvío chico es del resorte y no se toca, para no deshacer «Poner en 0 %».
    pub fn corregir(&mut self, ejes: &[(Eje, f32)]) -> bool {
        let mut cambio = false;
        for r in self.pedales.values_mut() {
            let Some((_, v)) = ejes.iter().find(|e| e.0 == r.eje) else { continue };
            if (v - r.suelto) / (r.fondo - r.suelto) < -0.12 {
                r.suelto = *v;
                cambio = true;
            }
        }
        cambio
    }
}

/// Un pedal suelto no vuelve siempre al mismo punto: se lo mira un rato y se guarda el valor más pisado.
/// Tiene que estar quieto: si no, se tomaría uno que todavía está subiendo. Con un sensor inquieto se espera hasta `PACIENCIA`.
const QUIETO: f32 = 0.03;
const ASENTAR: Duration = Duration::from_millis(800);
const PACIENCIA: Duration = Duration::from_secs(3);
const MIRAR_REPOSO: Duration = Duration::from_millis(1200);

/// Aprende un pedal: hay que pisarlo a fondo y soltarlo.
pub struct Aprendiz {
    base: Vec<(Eje, f32)>,
    mejor: Option<(Eje, f32)>,
    /// Cuándo se soltó, desde cuándo está quieto, y entre qué valores.
    suelto: Option<(Instant, Instant, f32, f32)>,
}

/// El de los dos más cercano al fondo.
fn mas_pisado(a: Option<f32>, b: f32, fondo: f32) -> f32 {
    a.filter(|a| (a - fondo).abs() < (b - fondo).abs()).unwrap_or(b)
}

impl Aprendiz {
    pub fn nuevo(ejes: &[(Eje, f32)]) -> Self {
        Self { base: ejes.to_vec(), mejor: None, suelto: None }
    }

    /// Ya se pisó y se soltó: falta que se quede quieto.
    pub fn soltado(&self) -> bool {
        self.suelto.is_some()
    }

    pub fn mirar(&mut self, ejes: &[(Eje, f32)], ahora: Instant) -> Option<Recorrido> {
        let base = |e: Eje| self.base.iter().find(|b| b.0 == e).map(|b| b.1);
        for (e, v) in ejes {
            // Hay ejes que valen cero hasta el primer movimiento: la base aparece tarde.
            let Some(b) = base(*e) else {
                self.base.push((*e, *v));
                return None;
            };
            if (v - b).abs() > self.mejor.map_or(0.4, |(m, x)| (x - base(m).unwrap_or(0.0)).abs()) {
                self.mejor = Some((*e, *v));
            }
        }
        let (e, fondo) = self.mejor?;
        let (b, v) = (base(e)?, ejes.iter().find(|x| x.0 == e)?.1);
        if (v - b).abs() >= 0.15 {
            self.suelto = None;
            return None;
        }
        let (solto, desde, min, max) = self.suelto.get_or_insert((ahora, ahora, v, v));
        (*min, *max) = (min.min(v), max.max(v));
        if *max - *min > QUIETO && ahora.duration_since(*solto) < PACIENCIA {
            (*desde, *min, *max) = (ahora, v, v);
        }
        (ahora.duration_since(*desde) >= ASENTAR).then(|| Recorrido { eje: e, suelto: mas_pisado(Some(*min), *max, fondo), fondo })
    }
}

/// Vuelve a medir dónde descansan los pedales ya identificados, sin tener que pisarlos.
pub struct Reposo {
    desde: Instant,
    l: Vec<(Pedal, Recorrido, Option<f32>)>,
}

impl Reposo {
    pub fn nuevo(g: &Aprendido, ejes: &[(Eje, f32)], ahora: Instant) -> Self {
        Self { desde: ahora, l: PEDALES.iter().filter_map(|(p, _)| Some((*p, g.recorrido(*p, ejes)?, None))).collect() }
    }

    pub fn mirar(&mut self, ejes: &[(Eje, f32)], ahora: Instant) -> Option<Vec<(Pedal, Recorrido)>> {
        for (_, r, visto) in &mut self.l {
            if let Some((_, v)) = ejes.iter().find(|e| e.0 == r.eje) {
                *visto = Some(mas_pisado(*visto, *v, r.fondo));
            }
        }
        // Uno que se está pisando no descansa ahí: queda como estaba.
        let bueno = |r: &Recorrido, v: f32| ((v - r.suelto) / (r.fondo - r.suelto)).abs() < 0.3;
        (ahora.duration_since(self.desde) >= MIRAR_REPOSO).then(|| self.l.iter().filter_map(|(p, r, v)| v.filter(|v| bueno(r, *v)).map(|v| (*p, Recorrido { suelto: v, ..*r }))).collect())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Aparato {
    pub ruta: String,
    /// Fabricante y modelo, para guardar lo aprendido.
    pub clave: String,
    pub nombre: String,
    pub tipo: Tipo,
    pub ajuste: Ajuste,
    /// Grados y fuerza que informa el propio volante.
    pub giro: Option<u16>,
    pub fuerza: Option<u8>,
    /// Por qué no se pudo hablar con un volante que informa sus ajustes.
    pub fallo: Option<String>,
    /// Cómo son los datos que manda.
    pub formato: String,
    /// Valores de 0 a 1.
    pub ejes: Vec<(Eje, f32)>,
    pub apretados: Vec<u16>,
    pub botones: u16,
    /// No se pudo abrir para leerlo.
    pub cerrado: bool,
}

#[derive(Default)]
pub struct Vista {
    pub lista: Vec<Aparato>,
    pub buscado: bool,
    pub error: Option<String>,
    pub prueba: Option<Prueba>,
    /// Último aviso que la ventana todavía no dibujó.
    avisado: Option<Instant>,
}

impl Vista {
    /// Copia para dibujar.
    pub fn mirar(&mut self) -> (Vec<Aparato>, bool, Option<String>) {
        self.avisado = None;
        (self.lista.clone(), self.buscado, self.error.clone())
    }

    /// Guarda lo leído y dice si hay que avisar a la ventana. Un volante puede mandar mil
    /// mensajes por segundo: con un aviso por dibujo alcanza, porque se dibuja lo último.
    fn anotar(&mut self, a: &Aparato) -> bool {
        // Aunque no cambie nada: lo que se mide también es que se quede quieto.
        if let Some(p) = self.prueba.as_mut().filter(|p| p.ruta == a.ruta) {
            p.sumar(a, Instant::now());
        }
        let Some(v) = self.lista.iter_mut().find(|v| v.ruta == a.ruta) else { return false };
        if v.ejes == a.ejes && v.apretados == a.apretados {
            return false;
        }
        v.ejes.clone_from(&a.ejes);
        v.apretados.clone_from(&a.apretados);
        if self.avisado.is_some_and(|t| t.elapsed() < Duration::from_millis(50)) {
            return false;
        }
        self.avisado = Some(Instant::now());
        true
    }

    /// Cambia la lista sin pisar lo que se leyó mientras se buscaba.
    fn poner(&mut self, mut l: Vec<Aparato>) -> bool {
        for a in &mut l {
            if let Some(v) = self.lista.iter().find(|v| v.ruta == a.ruta) {
                a.clone_from(v);
            }
        }
        // Se desconectó a mitad de la prueba.
        self.prueba = self.prueba.take().filter(|p| p.fase == Fase::Lista || l.iter().any(|a| a.ruta == p.ruta));
        let cambio = self.lista != l || !self.buscado;
        (self.lista, self.buscado) = (l, true);
        cambio
    }
}

pub enum Orden {
    /// La página está a la vista: solo entonces se lee.
    Activa(bool),
    Giro(String, u16),
    Centrado(String, u8),
    Fuerza(String, u8),
    Amortiguacion(String, u8),
    Friccion(String, u8),
    /// Pregunta todo lo que sirve para el informe. No cambia nada.
    Consultar(String),
    /// Un tirón suave hacia cada lado.
    Probar(String),
    /// Apaga todo lo que empuja o frena.
    Soltar(String),
}

impl Orden {
    fn ruta(&self) -> Option<&str> {
        match self {
            Orden::Activa(_) => None,
            Orden::Giro(r, _) | Orden::Centrado(r, _) | Orden::Fuerza(r, _) | Orden::Amortiguacion(r, _) | Orden::Friccion(r, _) | Orden::Probar(r) | Orden::Soltar(r) | Orden::Consultar(r) => Some(r),
        }
    }
}

/// Descripción de los datos que manda un aparato.
struct Formato {
    datos: PHIDP_PREPARSED_DATA,
    ejes: Vec<(Eje, i32, i32, u16, u16)>,
    botones: u16,
    /// Bytes de cada mensaje, con su número de informe.
    largo: usize,
}

// SAFETY: es memoria propia de este objeto; no depende del hilo.
unsafe impl Send for Formato {}

impl Drop for Formato {
    fn drop(&mut self) {
        unsafe { HidD_FreePreparsedData(self.datos) };
    }
}

fn normal(v: u32, min: i32, max: i32, bits: u16) -> f32 {
    let bits = bits.clamp(1, 32) as u32;
    let lleno = (u32::MAX >> (32 - bits)) as i64;
    let (v, min, max) = if min < 0 && max > min {
        // Con signo, en el ancho que tenga el campo.
        (((v << (32 - bits)) as i32 >> (32 - bits)) as i64, min as i64, max as i64)
    } else {
        // Un máximo negativo es un «todo unos» mal declarado, muy común.
        (v as i64 & lleno, min.max(0) as i64, if max <= min { lleno } else { max as i64 })
    };
    ((v - min) as f32 / (max - min).max(1) as f32).clamp(0.0, 1.0)
}

impl Formato {
    fn texto(&self) -> String {
        let l: Vec<_> = self.ejes.iter().map(|(e, min, max, bits, _)| format!("{} {min} a {max} ({bits} bits)", nombre_eje(*e))).collect();
        format!("mensajes de {} bytes, {} botones; {}", self.largo, self.botones, l.join(", "))
    }

    fn leer(ruta: &str) -> Option<Self> {
        unsafe {
            // Acceso cero: alcanza para la descripción y no molesta a quien lo esté usando.
            let h = CreateFileW(&HSTRING::from(ruta), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
            let mut datos = PHIDP_PREPARSED_DATA::default();
            let bien = HidD_GetPreparsedData(h, &mut datos);
            let _ = CloseHandle(h);
            if !bien {
                return None;
            }
            let mut f = Self { datos, ejes: Vec::new(), botones: 0, largo: 0 };
            let mut c = HIDP_CAPS::default();
            if HidP_GetCaps(datos, &mut c) != HIDP_STATUS_SUCCESS {
                return None;
            }
            f.largo = c.InputReportByteLength as usize;
            let mut n = c.NumberInputValueCaps;
            let mut l = vec![HIDP_VALUE_CAPS::default(); n as usize];
            if n > 0 && HidP_GetValueCaps(HidP_Input, l.as_mut_ptr(), &mut n, datos) == HIDP_STATUS_SUCCESS {
                for v in &l[..n as usize] {
                    let usos = if v.IsRange { v.Anonymous.Range.UsageMin..=v.Anonymous.Range.UsageMax } else { v.Anonymous.NotRange.Usage..=v.Anonymous.NotRange.Usage };
                    for u in usos {
                        let e = (v.UsagePage as u32) << 16 | u as u32;
                        let sirve = matches!(e, 0x1_0030..=0x1_0038 | 0x2_00BB | 0x2_00C4..=0x2_00C6 | 0x2_00C8);
                        if sirve && f.ejes.iter().all(|x| x.0 != e) {
                            f.ejes.push((e, v.LogicalMin, v.LogicalMax, v.BitSize, v.LinkCollection));
                        }
                    }
                }
            }
            f.botones = HidP_MaxUsageListLength(HidP_Input, Some(9), datos) as u16;
            Some(f)
        }
    }

    /// Actualiza solo lo que trae este mensaje: un aparato puede repartir sus datos en varios.
    fn aplicar(&self, m: &mut [u8], a: &mut Aparato) {
        for (e, min, max, bits, grupo) in &self.ejes {
            let mut v = 0;
            if unsafe { HidP_GetUsageValue(HidP_Input, (e >> 16) as u16, Some(*grupo), *e as u16, &mut v, self.datos, m) } != HIDP_STATUS_SUCCESS {
                continue;
            }
            let v = normal(v, *min, *max, *bits);
            match a.ejes.iter_mut().find(|x| x.0 == *e) {
                Some(x) => x.1 = v,
                None => a.ejes.push((*e, v)),
            }
        }
        if self.botones > 0 {
            let mut l = vec![0u16; self.botones as usize];
            let mut n = l.len() as u32;
            if unsafe { HidP_GetUsages(HidP_Input, 9, None, l.as_mut_ptr(), &mut n, self.datos, m) } == HIDP_STATUS_SUCCESS {
                l.truncate(n as usize);
                l.sort();
                a.apretados = l;
            }
        }
    }
}

// ---------- Ajustes de Logitech ----------

/// Volantes clásicos: siete bytes, con el número de informe 0 delante.
fn orden_giro(grados: u16) -> [u8; 8] {
    let [a, b] = grados.clamp(40, 900).to_le_bytes();
    [0, 0xF8, 0x81, a, b, 0, 0, 0]
}

fn ordenes_centrado(nivel: u8, momo: bool) -> Vec<[u8; 8]> {
    if nivel == 0 {
        return vec![[0, 0xF5, 0, 0, 0, 0, 0, 0]];
    }
    let m = nivel.min(100) as u32 * 0xFFFF / 100;
    let (mut a, b) = if m <= 0xAAAA { (0x0C * m, 0x80 * m) } else { (0x0C * 0xAAAA + 6 * (m - 0xAAAA), 0x80 * 0xAAAA + 0xFF * (m - 0xAAAA)) };
    if !momo {
        a >>= 1;
    }
    let (a, b) = ((a / 0xAAAA) as u8, (b / 0xAAAA) as u8);
    vec![[0, 0xFE, 0x0D, a, a, b, 0, 0], [0, 0x14, 0, 0, 0, 0, 0, 0]]
}

/// Efectos que quedan puestos en los clásicos. Usan las dos últimas de sus cuatro ranuras, las que un juego ocupa menos.
/// Los dos solo frenan el movimiento: no pueden mover el volante.
fn orden_amortiguar(nivel: u8) -> [u8; 8] {
    if nivel == 0 {
        return [0, 0x43, 0, 0, 0, 0, 0, 0];
    }
    let k = (nivel.min(100) as u16 * 15).div_ceil(100) as u8;
    [0, 0x41, 0x0C, k, 0, k, 0, 0xFF]
}

fn orden_friccion(nivel: u8) -> [u8; 8] {
    if nivel == 0 {
        return [0, 0x83, 0, 0, 0, 0, 0, 0];
    }
    let k = (nivel.min(100) as u16 * 255 / 100) as u8;
    [0, 0x81, 0x0E, k, k, 0xFF, 0, 0]
}

/// Fuerza de la prueba: un cuarto de la máxima.
const TIRON: i32 = 25;
const DURA_TIRON: Duration = Duration::from_millis(300);

/// Empuje constante en la primera ranura, de -100 a 100. Con 0 se detiene.
fn orden_empuje(nivel: i32) -> [u8; 8] {
    if nivel == 0 {
        return [0, 0x13, 0, 0, 0, 0, 0, 0];
    }
    [0, 0x11, 0x08, (0x80 + nivel.clamp(-100, 100) * 127 / 100) as u8, 0x80, 0, 0, 0]
}

const RESORTE: u8 = 0x06;
const AMORTIGUAR: u8 = 0x07;
const FRICCION: u8 = 0x08;
const EMPIEZA_SOLO: u8 = 0x80;

/// Efecto de resorte, amortiguación o fricción por HID++, sin límite de tiempo. `ranura` 0 pide una nueva.
fn efecto(ranura: u8, tipo: u8, nivel: u8) -> [u8; 18] {
    let n = nivel.min(100) as u32;
    // El resorte, con la misma proporción que usa Linux: un cuarto de coeficiente por cada tope.
    let (tope, coef) = if tipo == RESORTE { (n * 0x7FFF / 100, n * 0x1FFF / 100) } else { (0x7FFF, n * 0x7FFF / 100) };
    let ([t0, t1], [c0, c1]) = ((tope as u16).to_be_bytes(), (coef as u16).to_be_bytes());
    [ranura, tipo | EMPIEZA_SOLO, 0, 0, 0, 0, t0, t1, c0, c1, 0, 0, 0, 0, c0, c1, t0, t1]
}

/// Empuje constante por HID++, que el propio volante corta a los `ms`.
fn empuje(nivel: i32, ms: u16) -> [u8; 14] {
    let ([a, b], [t0, t1]) = (((nivel.clamp(-100, 100) * 0x7FFF / 100) as i16).to_be_bytes(), ms.to_be_bytes());
    [0, EMPIEZA_SOLO, t0, t1, 0, 0, a, b, 0, 0, 0, 0, 0, 0]
}

/// Ranura de cada efecto puesto por la app, por volante y tipo.
type Ranuras = BTreeMap<(String, u8), u8>;

/// G920 y G923 de Xbox, por HID++.
struct Hidpp {
    /// Windows separa el canal en partes, una por largo de mensaje, y la respuesta puede llegar por cualquiera.
    partes: Vec<HidDevice>,
    indice: u8,
    /// Tipo de mensaje que contestó: 0x11 es de 20 bytes y 0x12 de 64.
    tipo: u8,
}

/// Busca en un mensaje la respuesta a un pedido: sus datos, o el error que informó el volante.
fn respuesta(b: &[u8], indice: u8, funcion: u8) -> Option<Result<[u8; 16], u8>> {
    if b.len() < 7 || !matches!(b[0], 0x11 | 0x12) {
        return None;
    }
    if b[2..4] == [indice, funcion] {
        let mut r = [0; 16];
        let n = (b.len() - 4).min(16);
        r[..n].copy_from_slice(&b[4..4 + n]);
        return Some(Ok(r));
    }
    (b[2..5] == [0xFF, indice, funcion]).then_some(Err(b[5]))
}

const OCUPADO: u8 = 8;

impl Hidpp {
    fn abrir(api: &HidApi, pid: u16) -> Result<Self, String> {
        let l: Vec<_> = api.device_list().filter(|d| d.vendor_id() == LOGITECH && d.product_id() == pid && d.usage_page() >= 0xFF00).collect();
        registrar(&format!("canal de ajustes: {}", l.iter().map(|d| format!("{:04X}:{:04X} (parte {})", d.usage_page(), d.usage(), d.interface_number())).collect::<Vec<_>>().join(", ")));
        if l.is_empty() {
            return Err("Windows no muestra su canal de ajustes".into());
        }
        let partes: Vec<_> = l.iter().filter_map(|d| d.open_device(api).inspect_err(|e| registrar(&format!("no abre {:04X}:{:04X}: {e}", d.usage_page(), d.usage()))).ok()).collect();
        if partes.is_empty() {
            return Err("otro programa tiene tomado su canal de ajustes".into());
        }
        let cuantas = format!("{} de {} partes abiertas", partes.len(), l.len());
        let mut h = Self { partes, indice: 0, tipo: 0x11 };
        let r = h.pedir(0, 0x01, &[0x81, 0x23]).or_else(|_| {
            h.tipo = 0x12;
            h.pedir(0, 0x01, &[0x81, 0x23])
        });
        h.indice = r.map_err(|e| format!("{e}, {cuantas}"))?[0];
        if h.indice == 0 { Err("no ofrece los ajustes de fuerza".into()) } else { Ok(h) }
    }

    fn pedir(&self, indice: u8, funcion: u8, args: &[u8]) -> Result<[u8; 16], String> {
        // Los efectos con más de 16 datos no entran en un mensaje normal.
        let tipo = if args.len() > 16 { 0x12 } else { self.tipo };
        let mut m = [0; 64];
        m[..4].copy_from_slice(&[tipo, 0xFF, indice, funcion]);
        m[4..4 + args.len()].copy_from_slice(args);
        let m = &m[..if tipo == 0x12 { 64 } else { 20 }];
        for _ in 0..3 {
            // Cada parte acepta solo su tipo de mensaje.
            let mut errores = Vec::new();
            let parte = self.partes.iter().position(|d| d.write(m).inspect_err(|e| errores.push(e.to_string())).is_ok());
            registrar(&format!("> {} por la parte {}", hexa(m), parte.map_or(format!("ninguna: {}", errores.join("; ")), |p| (p + 1).to_string())));
            if parte.is_none() {
                return Err("no aceptó el mensaje".into());
            }
            match self.esperar(indice, funcion) {
                Some(Ok(r)) => return Ok(r),
                Some(Err(OCUPADO)) => std::thread::sleep(Duration::from_millis(30)),
                Some(Err(e)) => return Err(format!("respondió con el error {e}")),
                None => return Err("no contestó".into()),
            }
        }
        Err("está ocupado".into())
    }

    fn esperar(&self, indice: u8, funcion: u8) -> Option<Result<[u8; 16], u8>> {
        let limite = Instant::now() + Duration::from_millis(600);
        let mut b = [0; 64];
        while Instant::now() < limite {
            for (i, d) in self.partes.iter().enumerate() {
                let n = d.read_timeout(&mut b, 10).unwrap_or(0);
                if n > 0 {
                    registrar(&format!("< {} por la parte {}", hexa(&b[..n]), i + 1));
                }
                if let Some(r) = respuesta(&b[..n], indice, funcion) {
                    return Some(r);
                }
            }
        }
        registrar("< nada en 0,6 s");
        None
    }

    /// Pone, cambia o quita un efecto que se queda en el volante.
    fn poner(&self, ruta: &str, tipo: u8, nivel: u8, ranuras: &mut Ranuras) -> Result<(), String> {
        let clave = (ruta.to_string(), tipo);
        if nivel == 0 {
            // Uno puesto antes de abrir la app no se conoce: ese se va con «Quitar las fuerzas».
            return ranuras.remove(&clave).map_or(Ok(()), |r| self.pedir(self.indice, 0x41, &[r]).map(drop));
        }
        // Lo primero que se pone parte de cero, para no sumarse a lo que dejó una sesión anterior.
        if !ranuras.keys().any(|k| k.0 == ruta) {
            self.soltar()?;
        }
        match self.pedir(self.indice, 0x21, &efecto(ranuras.get(&clave).copied().unwrap_or(0), tipo, nivel))?[0] {
            0 => Err("no le queda lugar para el efecto".into()),
            r => {
                ranuras.insert(clave, r);
                Ok(())
            }
        }
    }

    /// Borra todos los efectos. También puede volver al giro y la fuerza de fábrica: se reponen.
    fn soltar(&self) -> Result<(), String> {
        let estado = self.estado();
        self.pedir(self.indice, 0x11, &[])?;
        let (giro, fuerza) = estado?;
        self.giro(giro)?;
        self.fuerza(fuerza)
    }

    fn tirones(&self) -> Result<(), String> {
        [-TIRON, TIRON].into_iter().try_for_each(|n| {
            let r = self.pedir(self.indice, 0x21, &empuje(n, DURA_TIRON.as_millis() as u16))?[0];
            std::thread::sleep(DURA_TIRON + Duration::from_millis(100));
            if r == 0 { Err("no le queda lugar para el efecto".into()) } else { self.pedir(self.indice, 0x41, &[r]).map(drop) }
        })
    }

    fn estado(&self) -> Result<(u16, u8), String> {
        let dos = |f| self.pedir(self.indice, f, &[]).map(|r| u16::from_be_bytes([r[0], r[1]]));
        Ok((dos(0x51)?, (dos(0x71)? as u32 * 100).div_ceil(0xFFFF) as u8))
    }

    fn giro(&self, g: u16) -> Result<(), String> {
        self.pedir(self.indice, 0x61, &g.clamp(180, 900).to_be_bytes()).map(drop)
    }

    fn fuerza(&self, n: u8) -> Result<(), String> {
        // Los dos últimos bytes son el refuerzo: se deja como esté.
        let r = self.pedir(self.indice, 0x71, &[])?;
        let [a, b] = ((n.min(100) as u32 * 0xFFFF / 100) as u16).to_be_bytes();
        self.pedir(self.indice, 0x81, &[a, b, r[2], r[3]]).map(drop)
    }
}

impl Aparato {
    fn poner_estado(&mut self, r: Result<(u16, u8), String>) {
        (self.giro, self.fuerza, self.fallo) = match r {
            Ok((g, f)) => (Some(g), Some(f), None),
            Err(e) => (None, None, Some(e)),
        };
    }
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
}

impl Control {
    pub fn iniciar(avisar: impl Fn() + Send + Sync + 'static) -> Self {
        let vista = Arc::new(Mutex::new(Vista::default()));
        let (tx, rx) = channel();
        let v = vista.clone();
        std::thread::spawn(move || trabajar(rx, v, Arc::new(avisar)));
        Self { vista, tx }
    }

    pub fn simulado(con_aparatos: bool) -> Self {
        let base = |nombre: &str, tipo| Aparato { ruta: nombre.into(), clave: nombre.into(), nombre: nombre.into(), tipo, ajuste: Ajuste::No, giro: None, fuerza: None, fallo: None, formato: String::new(), ejes: vec![], apretados: vec![], botones: 0, cerrado: false };
        let lista = if con_aparatos {
            vec![
                Aparato { ajuste: Ajuste::Giro, ejes: vec![(EJE_X, 0.58), (0x1_0031, 0.35), (0x1_0032, 1.0), (0x1_0035, 0.9)], apretados: vec![5, 15], botones: 25, ..base("Logitech G29", Tipo::Volante) },
                Aparato { ejes: vec![(0x2_00C4, 0.7), (0x2_00C5, 0.1), (0x2_00C6, 0.0)], ..base("Heusinkveld Sprint Pedals", Tipo::Pedales) },
                Aparato { ejes: vec![(EJE_X, 0.5)], botones: 14, ..base("Wireless Controller", Tipo::Otro) },
            ]
        } else {
            vec![]
        };
        let prueba = (cfg!(debug_assertions) && std::env::var("LUCKY_PRUEBA").is_ok()).then(|| crate::prueba_volante::ejemplo(&lista[if std::env::var("LUCKY_PRUEBA").is_ok_and(|v| v == "fuerza") { 0 } else { 1 }]));
        Self { vista: Arc::new(Mutex::new(Vista { lista, prueba, buscado: true, ..Default::default() })), tx: channel().0 }
    }

    pub fn enviar(&self, o: Orden) {
        let _ = self.tx.send(o);
    }
}

fn es_control(d: &DeviceInfo) -> bool {
    matches!((d.usage_page(), d.usage()), (1, 4 | 5 | 8) | (2, _))
}

fn buscar(api: &HidApi, viejos: &[Aparato]) -> Vec<Aparato> {
    let mut r: Vec<Aparato> = api
        .device_list()
        .filter(|d| es_control(d))
        .map(|d| {
            let ruta = d.path().to_string_lossy().into_owned();
            if let Some(a) = viejos.iter().find(|a| a.ruta == ruta) {
                return a.clone();
            }
            let (tipo, nombre) = reconocer(d.vendor_id(), d.product_id(), d.product_string().unwrap_or_default().trim());
            let ajuste = ajuste(d.vendor_id(), d.product_id());
            let mut a = Aparato { clave: format!("{:04x}:{:04x}", d.vendor_id(), d.product_id()), ruta, nombre, tipo, ajuste, giro: None, fuerza: None, fallo: None, formato: String::new(), ejes: vec![], apretados: vec![], botones: 0, cerrado: false };
            if ajuste == Ajuste::Hidpp {
                a.poner_estado(Hidpp::abrir(api, d.product_id()).and_then(|h| h.estado()));
            }
            a
        })
        .collect();
    r.sort_by(|a, b| (a.tipo, &a.nombre, &a.ruta).cmp(&(b.tipo, &b.nombre, &b.ruta)));
    r.dedup_by(|a, b| a.ruta == b.ruta);
    r
}

fn escribir(api: &HidApi, a: &mut Aparato, o: &Orden, ranuras: &mut Ranuras) -> Result<(), String> {
    let pid = u16::from_str_radix(&a.clave[5..], 16).unwrap_or(0);
    if let Orden::Consultar(_) = o {
        registrar(&format!("programas de Logitech abiertos: {}", programas_logitech()));
    }
    let mudo = || "El volante no aceptó el cambio. Si tienes G HUB abierto, ciérralo y prueba otra vez".to_string();
    match (a.ajuste, o) {
        (Ajuste::Hidpp, _) => {
            let con = |e: String| format!("El volante no aceptó el cambio: {e}. Si tienes G HUB o un juego abierto, ciérralo y prueba otra vez");
            let h = Hidpp::abrir(api, pid).map_err(con)?;
            let r = match o {
                Orden::Giro(_, g) => h.giro(*g),
                Orden::Fuerza(_, f) => h.fuerza(*f),
                Orden::Centrado(_, n) => h.poner(&a.ruta, RESORTE, *n, ranuras),
                Orden::Amortiguacion(_, n) => h.poner(&a.ruta, AMORTIGUAR, *n, ranuras),
                Orden::Friccion(_, n) => h.poner(&a.ruta, FRICCION, *n, ranuras),
                Orden::Probar(_) => h.tirones(),
                Orden::Soltar(_) => {
                    ranuras.retain(|k, _| k.0 != a.ruta);
                    h.soltar()
                }
                // Cuántos efectos admite; el resto se pregunta abajo.
                Orden::Consultar(_) => h.pedir(h.indice, 0x01, &[]).map(drop),
                Orden::Activa(_) => Ok(()),
            };
            a.poner_estado(h.estado());
            r.map_err(con)
        }
        (Ajuste::Giro | Ajuste::Centrado, Orden::Centrado(..) | Orden::Probar(_) | Orden::Soltar(_)) | (Ajuste::Giro, Orden::Giro(..) | Orden::Amortiguacion(..) | Orden::Friccion(..)) => {
            let l = match o {
                Orden::Giro(_, g) => vec![orden_giro(*g)],
                Orden::Centrado(_, n) => ordenes_centrado(*n, matches!(pid, 0xC295 | 0xCA03)),
                Orden::Amortiguacion(_, n) => vec![orden_amortiguar(*n)],
                Orden::Friccion(_, n) => vec![orden_friccion(*n)],
                // Detiene las cuatro ranuras y el centrado.
                Orden::Soltar(_) => vec![[0, 0xF3, 0, 0, 0, 0, 0, 0], [0, 0xF5, 0, 0, 0, 0, 0, 0]],
                _ => vec![],
            };
            let ruta = std::ffi::CString::new(a.ruta.as_str()).map_err(|_| mudo())?;
            let d = api.open_path(&ruta).map_err(|e| {
                registrar(&format!("no abre: {e}"));
                mudo()
            })?;
            let mandar = |m: &[u8; 8]| {
                let r = d.write(m);
                registrar(&format!("> {}{}", hexa(&m[1..]), r.as_ref().err().map_or(String::new(), |e| format!(": {e}"))));
                r
            };
            if let Orden::Probar(_) = o {
                let bien = [-TIRON, TIRON].into_iter().all(|n| {
                    let bien = mandar(&orden_empuje(n)).is_ok();
                    std::thread::sleep(DURA_TIRON);
                    bien
                });
                // Estos no se detienen solos: si falla, se insiste.
                let quieto = (0..5).any(|_| mandar(&orden_empuje(0)).is_ok() || { std::thread::sleep(Duration::from_millis(50)); false });
                return match (bien, quieto) {
                    (true, true) => Ok(()),
                    (_, true) => Err(mudo()),
                    _ => Err("El volante no respondió al detenerlo. Si sigue empujando, desconéctalo del USB".into()),
                };
            }
            l.iter().try_for_each(|m| mandar(m).map(drop)).map_err(|_| mudo())
        }
        (_, Orden::Consultar(_)) => Ok(()),
        _ => Err("Este modelo no admite el cambio".into()),
    }
}

/// Lee un aparato en su propio hilo: Windows lo despierta apenas llega cada mensaje.
struct Lector {
    sigue: Arc<AtomicBool>,
    hilo: JoinHandle<()>,
}

impl Lector {
    fn iniciar(d: HidDevice, f: Formato, a: Aparato, vista: Arc<Mutex<Vista>>, avisar: Avisar) -> Self {
        let sigue = Arc::new(AtomicBool::new(true));
        let s = sigue.clone();
        Self { sigue, hilo: std::thread::spawn(move || leer(|b, ms| d.read_timeout(b, ms).ok(), &f, a, &s, &vista, &avisar)) }
    }
}

impl Drop for Lector {
    fn drop(&mut self) {
        self.sigue.store(false, Ordering::Relaxed);
    }
}

/// `recibir` espera un mensaje hasta tantos milisegundos; `None` es que se desconectó.
fn leer(mut recibir: impl FnMut(&mut [u8], i32) -> Option<usize>, f: &Formato, mut a: Aparato, sigue: &AtomicBool, vista: &Mutex<Vista>, avisar: &Avisar) {
    let mut b = [0; 1024];
    while sigue.load(Ordering::Relaxed) {
        // Se espera el primero y se vacía la cola: importan los últimos valores.
        let mut espera = 100;
        for _ in 0..64 {
            match recibir(&mut b[..1023], espera) {
                Some(0) => break,
                Some(n) => {
                    // hidapi quita el número de informe cuando es 0, y HidP lo necesita.
                    let sin = n < f.largo;
                    if sin {
                        b.copy_within(0..n, 1);
                        b[0] = 0;
                    }
                    f.aplicar(&mut b[..n + sin as usize], &mut a);
                }
                // Se desconectó: el buscador lo vuelve a abrir si regresa.
                None => return,
            }
            espera = 0;
        }
        if sigue.load(Ordering::Relaxed) && vista.lock().unwrap().anotar(&a) {
            avisar();
        }
    }
}

type Avisar = Arc<dyn Fn() + Send + Sync>;

/// Cada cuánto se mira si se conectó o desconectó algo.
const MIRAR: Duration = Duration::from_secs(2);

fn trabajar(rx: Receiver<Orden>, vista: Arc<Mutex<Vista>>, avisar: Avisar) {
    let Ok(mut aparatos) = Aparatos::nuevo() else { return };
    let mut activa = false;
    let mut lectores: BTreeMap<String, Lector> = BTreeMap::new();
    let mut ranuras = Ranuras::new();
    let mut intentos = BTreeMap::new();
    let mut proxima = Instant::now();
    loop {
        let espera = if activa { proxima.saturating_duration_since(Instant::now()) } else { Duration::from_secs(3600) };
        match rx.recv_timeout(espera) {
            Ok(Orden::Activa(a)) => {
                activa = a;
                proxima = Instant::now();
                if !activa {
                    lectores.clear();
                }
            }
            Ok(o) => {
                let Some(r) = o.ruta() else { continue };
                let a = vista.lock().unwrap().lista.iter().find(|a| a.ruta == r).cloned();
                if let Some(mut a) = a {
                    let e = escribir(&aparatos.api, &mut a, &o, &mut ranuras).err();
                    if let Some(e) = &e {
                        registrar(e);
                    }
                    let mut v = vista.lock().unwrap();
                    if matches!(o, Orden::Probar(_)) && let Some(p) = v.prueba.as_mut().filter(|p| p.ruta == a.ruta) {
                        p.contesto(e.clone().map_or(Ok(()), Err), Instant::now());
                    }
                    // Una consulta que falla ya se cuenta en la página y en el informe.
                    v.error = e.filter(|_| !matches!(o, Orden::Consultar(_)));
                    if let Some(x) = v.lista.iter_mut().find(|x| x.ruta == a.ruta) {
                        (x.giro, x.fuerza, x.fallo) = (a.giro, a.fuerza, a.fallo);
                    }
                    drop(v);
                    avisar();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if !activa || Instant::now() < proxima {
            continue;
        }
        proxima = Instant::now() + MIRAR;
        lectores.retain(|_, l| !l.hilo.is_finished());
        let renovada = aparatos.renovar().unwrap_or(false);
        let mut cambio = false;
        if renovada || !vista.lock().unwrap().buscado {
            let viejos = vista.lock().unwrap().lista.clone();
            let l = buscar(&aparatos.api, &viejos);
            lectores.retain(|r, _| l.iter().any(|a| a.ruta == *r));
            // Al desconectarse, el volante olvida sus efectos.
            ranuras.retain(|k, _| l.iter().any(|a| a.ruta == k.0));
            cambio = vista.lock().unwrap().poner(l);
        }
        // Recién conectado puede no contestar, y G HUB puede estar usándolo: se insiste unas veces.
        let mudos: Vec<_> = vista.lock().unwrap().lista.iter().filter(|a| a.fallo.is_some()).cloned().collect();
        intentos.retain(|r, _| mudos.iter().any(|a| a.ruta == *r));
        for mut a in mudos {
            let n = intentos.entry(a.ruta.clone()).or_insert(0u8);
            if *n >= 5 {
                continue;
            }
            *n += 1;
            let pid = u16::from_str_radix(&a.clave[5..], 16).unwrap_or(0);
            a.poner_estado(Hidpp::abrir(&aparatos.api, pid).and_then(|h| h.estado()));
            if let Some(v) = vista.lock().unwrap().lista.iter_mut().find(|v| v.ruta == a.ruta) {
                cambio |= v.fallo != a.fallo;
                (v.giro, v.fuerza, v.fallo) = (a.giro, a.fuerza, a.fallo);
            }
        }
        // Los que faltan abrir: nuevos, reconectados o que otro programa tenía tomados.
        let faltan: Vec<_> = vista.lock().unwrap().lista.iter().filter(|a| !lectores.contains_key(&a.ruta)).cloned().collect();
        for mut a in faltan {
            let d = std::ffi::CString::new(a.ruta.as_str()).ok().and_then(|c| aparatos.api.open_path(&c).ok());
            let x = d.zip(Formato::leer(&a.ruta));
            let botones = x.as_ref().map_or(a.botones, |x| x.1.botones);
            if (a.cerrado, a.botones) != (x.is_none(), botones) {
                cambio = true;
                (a.cerrado, a.botones) = (x.is_none(), botones);
                if let Some(v) = vista.lock().unwrap().lista.iter_mut().find(|v| v.ruta == a.ruta) {
                    (v.cerrado, v.botones) = (a.cerrado, a.botones);
                }
            }
            if let Some((d, f)) = x {
                if let Some(v) = vista.lock().unwrap().lista.iter_mut().find(|v| v.ruta == a.ruta) {
                    v.formato = f.texto();
                }
                lectores.insert(a.ruta.clone(), Lector::iniciar(d, f, a, vista.clone(), avisar.clone()));
            }
        }
        if cambio {
            avisar();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce() {
        let t = |v, p, n| reconocer(v, p, n);
        assert_eq!(t(LOGITECH, 0xC24F, "G29 Driving Force Racing Wheel"), (Tipo::Volante, "Logitech G29".into()));
        assert_eq!(t(0x044F, 0xB371, "T-LCM Pedals"), (Tipo::Pedales, "Thrustmaster T-LCM Pedals".into()));
        assert_eq!(t(0x044F, 0xB660, "TH8A Shifter"), (Tipo::Cambios, "Thrustmaster TH8A Shifter".into()));
        assert_eq!(t(0x346E, 0x1234, "MOZA Racing"), (Tipo::Volante, "MOZA Racing".into()));
        assert_eq!(t(0x054C, 0x0CE6, "Wireless Controller").0, Tipo::Otro);
        // Un joystick de vuelo de Thrustmaster no es un volante.
        assert_eq!(t(0x044F, 0xB10A, "T.16000M").0, Tipo::Otro);
    }

    #[test]
    fn valores() {
        assert_eq!(normal(0, 0, 255, 8), 0.0);
        assert_eq!(normal(255, 0, 255, 8), 1.0);
        assert_eq!(normal(0xFFFF, 0, -1, 16), 1.0);
        assert!((normal(0, -32768, 32767, 16) - 0.5).abs() < 0.001);
        assert_eq!(normal(0x8000, -32768, 32767, 16), 0.0);
    }

    #[test]
    fn mensajes_de_logitech() {
        assert_eq!(orden_giro(900), [0, 0xF8, 0x81, 0x84, 3, 0, 0, 0]);
        assert_eq!(orden_giro(5)[3], 40);
        assert_eq!(ordenes_centrado(0, false), [[0, 0xF5, 0, 0, 0, 0, 0, 0]]);
        let l = ordenes_centrado(100, false);
        assert_eq!((l[0], l[1][1]), ([0, 0xFE, 0x0D, 7, 7, 0xFF, 0, 0], 0x14));
    }

    #[test]
    fn fuerzas_de_logitech() {
        assert_eq!(orden_amortiguar(100), [0, 0x41, 0x0C, 15, 0, 15, 0, 0xFF]);
        assert_eq!((orden_amortiguar(1)[3], orden_amortiguar(0)[1]), (1, 0x43));
        assert_eq!((orden_friccion(100), orden_friccion(0)[1]), ([0, 0x81, 0x0E, 255, 255, 0xFF, 0, 0], 0x83));
        assert_eq!((orden_empuje(-25)[3], orden_empuje(25)[3], orden_empuje(0)[1]), (0x80 - 31, 0x80 + 31, 0x13));
        assert_eq!((orden_empuje(-900)[3], orden_empuje(900)[3]), (1, 255));
        // Centrado al máximo, igual que lo arma Linux: topes 7FFF y coeficientes 1FFF.
        assert_eq!(efecto(0, RESORTE, 100), [0, 0x86, 0, 0, 0, 0, 0x7F, 0xFF, 0x1F, 0xFF, 0, 0, 0, 0, 0x1F, 0xFF, 0x7F, 0xFF]);
        assert_eq!(efecto(3, AMORTIGUAR, 50)[..10], [3, 0x87, 0, 0, 0, 0, 0x7F, 0xFF, 0x3F, 0xFF]);
        let e = empuje(-25, 300);
        assert_eq!((e[1], &e[2..4], i16::from_be_bytes([e[6], e[7]])), (0x80, &[1, 0x2C][..], -8191));
    }

    #[test]
    fn un_aviso_por_dibujo() {
        let c = Control::simulado(true);
        let mut v = c.vista.lock().unwrap();
        let mut a = v.lista[0].clone();
        assert!(!v.anotar(&a));
        a.ejes[0].1 = 0.1;
        assert!(v.anotar(&a));
        a.ejes[0].1 = 0.2;
        // La ventana aún no dibujó: no hace falta otro aviso, y verá el último valor.
        assert!(!v.anotar(&a));
        assert_eq!(v.mirar().0[0].ejes[0].1, 0.2);
        a.ejes[0].1 = 0.3;
        assert!(v.anotar(&a));
        // Una búsqueda que empezó antes no trae de vuelta valores viejos.
        let mut l = v.lista.clone();
        l[0].ejes[0].1 = 0.9;
        l.pop();
        assert!(v.poner(l));
        assert_eq!((v.lista.len(), v.lista[0].ejes[0].1), (2, 0.3));
    }

    #[test]
    fn aprende_un_pedal() {
        // Suelto en 1, como en los Logitech; el volante se mueve un poco en el medio.
        let mut a = Aprendiz::nuevo(&[(EJE_X, 0.5), (0x1_0031, 1.0)]);
        let t = Instant::now();
        let mut m = |v: f32, ms: u64| a.mirar(&[(EJE_X, 0.6), (0x1_0031, v)], t + Duration::from_millis(ms));
        // Sube despacio: aunque ya esté cerca, no vale hasta que se queda quieto.
        assert!([(0.4, 0), (0.02, 100), (0.86, 200), (0.87, 700), (0.9, 900), (0.95, 1300), (0.97, 1600)].into_iter().all(|(v, ms)| m(v, ms).is_none()));
        let r = m(0.96, 2200).unwrap();
        assert_eq!((r.eje, r.suelto, r.fondo), (0x1_0031, 0.95, 0.02));
        assert!(r.valor(0.02) == 1.0 && r.valor(1.0) == 0.0 && r.valor(0.95) == 0.0);
        // Uno que nunca se queda quieto termina igual, con su valor más pisado.
        let mut a = Aprendiz::nuevo(&[(0x1_0031, 1.0)]);
        a.mirar(&[(0x1_0031, 0.0)], t);
        let r = (1..100).find_map(|i| a.mirar(&[(0x1_0031, if i % 2 == 0 { 1.0 } else { 0.92 })], t + Duration::from_millis(i * 100))).unwrap();
        assert_eq!(r.suelto, 0.92);
    }

    #[test]
    fn suelto_a_medio_pisar() {
        // El acelerador de un G920 que quedó en -20 %.
        let e = 0x1_0031;
        let mut g = Aprendido::default();
        g.pedales.insert(Pedal::Acelerador, Recorrido { eje: e, suelto: 0.832, fondo: 0.02 });
        assert!(!g.corregir(&[(e, 0.5)]) && !g.corregir(&[(e, 0.9)]));
        assert!(g.corregir(&[(e, 1.0)]) && !g.corregir(&[(e, 1.0)]));
        assert_eq!(g.pedales[&Pedal::Acelerador].suelto, 1.0);
        assert!(g.pedal(Pedal::Acelerador, &[(e, 0.88)]).unwrap() > 0.05);
    }

    #[test]
    fn registro_corto() {
        assert_eq!(hexa(&[0x11, 0xFF, 0, 1, 0x81, 0x23, 0, 0, 0]), "11 FF 00 01 81 23");
        assert_eq!((hexa(&[0; 9]), hexa(&[])), ("00 00 00 00".into(), String::new()));
        (0..200).for_each(|i| registrar(&i.to_string()));
        assert!(registro().len() <= 80);
        println!("{}", programas_logitech());
    }

    #[test]
    fn respuestas_del_volante() {
        let mut b = [0u8; 64];
        b[..6].copy_from_slice(&[0x12, 0xFF, 9, 0x51, 0x03, 0x84]);
        assert_eq!(respuesta(&b, 9, 0x51).unwrap().unwrap()[..2], [3, 0x84]);
        assert!(respuesta(&b, 9, 0x71).is_none() && respuesta(&[], 9, 0x51).is_none());
        b[0] = 0x11;
        assert!(respuesta(&b[..20], 9, 0x51).unwrap().is_ok());
        b[..6].copy_from_slice(&[0x11, 0xFF, 0xFF, 9, 0x51, 8]);
        assert_eq!(respuesta(&b[..20], 9, 0x51), Some(Err(OCUPADO)));
    }

    #[test]
    fn embrague_en_cero() {
        // Lo que ya estaba identificado, con un reposo que varía entre 2 y 6 %.
        let e = 0x1_0035;
        let mut g = Aprendido::default();
        g.pedales.insert(Pedal::Embrague, Recorrido { eje: e, suelto: 1.0, fondo: 0.0 });
        for v in [0.98, 0.97, 0.94] {
            assert!(g.pedal(Pedal::Embrague, &[(e, v)]).unwrap() < 0.001);
        }
        assert!((g.pedal(Pedal::Embrague, &[(e, 0.5)]).unwrap() - 0.5).abs() < 0.03);
        // Con más desvío, se vuelve a medir; uno pisado queda como estaba.
        let t = Instant::now();
        let mide = |v: [f32; 2]| {
            let mut r = Reposo::nuevo(&g, &[], t);
            assert!(r.mirar(&[(e, v[0])], t).is_none());
            r.mirar(&[(e, v[1])], t + MIRAR_REPOSO).unwrap()
        };
        assert_eq!(mide([0.85, 0.9]), [(Pedal::Embrague, Recorrido { eje: e, suelto: 0.85, fondo: 0.0 })]);
        assert!(mide([0.9, 0.2]).is_empty());
        // Los que se identifican solos también se pueden medir.
        let l = [(0x2_00C6, 0.12)];
        let r = Reposo::nuevo(&Aprendido::default(), &l, t).mirar(&l, t + MIRAR_REPOSO).unwrap();
        assert_eq!((r.len(), r[0].1.suelto), (1, 0.12));
    }

    /// La lectura de formatos contra los mouses conectados: solo pide su descripción a Windows.
    #[test]
    #[ignore]
    fn formatos_reales() {
        let api = HidApi::new().unwrap();
        let l: Vec<_> = api.device_list().filter(|d| d.usage_page() == 1 && d.usage() == 2).collect();
        assert!(!l.is_empty());
        for d in l {
            let f = Formato::leer(&d.path().to_string_lossy()).expect("sin formato");
            let id = informe(&f);
            let mut a = Aparato { ruta: String::new(), clave: String::new(), nombre: String::new(), tipo: Tipo::Otro, ajuste: Ajuste::No, giro: None, fuerza: None, fallo: None, formato: String::new(), ejes: vec![], apretados: vec![], botones: 0, cerrado: false };
            let mut m = vec![0; f.largo];
            m[0] = id;
            // Se arma un mensaje con los botones 1 y 3, y se lo vuelve a leer.
            let (mut u, mut n) = ([1u16, 3], 2);
            assert_eq!(unsafe { HidP_SetUsages(HidP_Input, 9, None, u.as_mut_ptr(), &mut n, f.datos, &mut m) }, HIDP_STATUS_SUCCESS);
            f.aplicar(&mut m, &mut a);
            println!("{:?} {:?} {:?} {}", d.product_string(), a.ejes, a.apretados, f.botones);
            assert_eq!(a.apretados, [1, 3]);
            assert!(a.ejes.iter().any(|e| e.0 == EJE_X && (e.1 - 0.5).abs() < 0.01));
        }
    }

    fn informe(f: &Formato) -> u8 {
        let mut c = HIDP_CAPS::default();
        let _ = unsafe { HidP_GetCaps(f.datos, &mut c) };
        let mut n = c.NumberInputButtonCaps;
        let mut l = vec![HIDP_BUTTON_CAPS::default(); n as usize];
        let _ = unsafe { HidP_GetButtonCaps(HidP_Input, l.as_mut_ptr(), &mut n, f.datos) };
        l.iter().find(|b| b.UsagePage == 9).unwrap().ReportID
    }

    /// Demora desde que llega un mensaje hasta que la ventana puede dibujarlo, con un aparato
    /// de mentira que manda mil por segundo y el formato de un mouse real.
    #[test]
    #[ignore]
    fn demora_de_lectura() {
        let api = HidApi::new().unwrap();
        let d = api.device_list().find(|d| d.usage_page() == 1 && d.usage() == 2).unwrap();
        let f = Formato::leer(&d.path().to_string_lossy()).unwrap();
        let (id, largo, datos) = (informe(&f), f.largo, f.datos);
        let mensaje = |b: u16| {
            let mut m = vec![0; largo];
            m[0] = id;
            let (mut u, mut n) = ([b], 1);
            assert_eq!(unsafe { HidP_SetUsages(HidP_Input, 9, None, u.as_mut_ptr(), &mut n, datos, &mut m) }, HIDP_STATUS_SUCCESS);
            m
        };
        let c = Control::simulado(true);
        let a = c.vista.lock().unwrap().lista[0].clone();
        let (tx, rx) = channel::<Vec<u8>>();
        let (sigue, vista) = (Arc::new(AtomicBool::new(true)), c.vista.clone());
        let hilo = std::thread::spawn(move || {
            let recibir = |b: &mut [u8], ms: i32| match rx.recv_timeout(Duration::from_millis(ms as u64)) {
                Ok(m) => {
                    b[..m.len()].copy_from_slice(&m);
                    Some(m.len())
                }
                Err(RecvTimeoutError::Timeout) => Some(0),
                Err(_) => None,
            };
            let avisar: Avisar = Arc::new(|| {});
            leer(recibir, &f, a, &sigue, &vista, &avisar);
        });
        let mut l = Vec::new();
        for i in 0..3000u16 {
            let b = 1 + i % 2;
            let t = Instant::now();
            tx.send(mensaje(b)).unwrap();
            while c.vista.lock().unwrap().lista[0].apretados != [b] {
                assert!(t.elapsed() < Duration::from_secs(1));
                std::hint::spin_loop();
            }
            l.push(t.elapsed());
            while t.elapsed() < Duration::from_millis(1) {}
        }
        l.sort();
        println!("mitad {:?}, 99 % {:?}, peor {:?}", l[1500], l[2970], l[2999]);
        assert!(l[2970] < Duration::from_millis(2));
        drop(tx);
        hilo.join().unwrap();
    }

    /// Lee los controles de juego conectados durante un segundo. No les escribe nada.
    #[test]
    #[ignore]
    fn leer_controles_reales() {
        let c = Control::iniciar(|| {});
        c.enviar(Orden::Activa(true));
        std::thread::sleep(Duration::from_millis(1500));
        println!("{:#?}", c.vista.lock().unwrap().lista);
    }
}
