//! Tabletas gráficas: cuál está conectada y, si se elige, su manejo sin el programa de la marca.
//!
//! Los modelos salen de OpenTabletDriver (`assets/tabletas.json`). Mientras la app no la maneja,
//! a la tableta no se le escribe nada: solo se leen su descripción y su nombre.

mod informes;
mod salida;

pub use informes::Lapiz;
pub use salida::{Pantalla, captura, elegida, pantallas, propia};

use crate::acciones::Accion;
use crate::aparatos::Aparatos;
use hidapi::HidDevice;
use informes::{Informe, Memoria};
use salida::Salida;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::*;
use windows::core::HSTRING;

/// Una de las formas en que se presenta un modelo.
#[derive(Deserialize)]
pub struct Identidad {
    v: u16,
    p: u16,
    /// Largo de los mensajes que manda y que recibe; 0 es cualquiera.
    l: u16,
    s: u16,
    #[serde(rename = "f")]
    pub familia: String,
    /// El primer byte de cada mensaje no cuenta.
    #[serde(default)]
    salta: bool,
    /// (número de texto interno, formas posibles)
    #[serde(default)]
    c: Vec<(i32, Vec<String>)>,
    /// Lo que hay que pedirle o mandarle para que use sus propios mensajes.
    #[serde(default)]
    a: Vec<i32>,
    #[serde(default)]
    g: Vec<Vec<u8>>,
    #[serde(default)]
    o: Vec<Vec<u8>>,
    #[serde(default)]
    i: Option<u8>,
}

#[derive(Deserialize)]
pub struct Modelo {
    #[serde(rename = "n")]
    pub nombre: String,
    #[serde(rename = "m")]
    pub marca: String,
    /// Milímetros.
    #[serde(rename = "w")]
    pub ancho: f32,
    #[serde(rename = "h")]
    pub alto: f32,
    x: f32,
    y: f32,
    #[serde(rename = "p")]
    pub presion: u32,
    #[serde(rename = "b")]
    pub botones: u8,
    #[serde(rename = "t")]
    pub teclas: u8,
    /// Una por rueda: 0 si gira por pasos, o el último lugar del anillo.
    #[serde(rename = "r", default)]
    pub ruedas: Vec<u32>,
    #[serde(default)]
    e: u64,
    #[serde(rename = "i")]
    pub lapiz: Vec<Identidad>,
    #[serde(rename = "k", default)]
    pub aparte: Vec<Identidad>,
}

impl Modelo {
    /// Se dibuja sobre su propia pantalla. Los datos no lo dicen: se sabe por la línea del modelo.
    pub fn con_pantalla(&self) -> bool {
        const LINEAS: [&str; 21] = ["Artist ", "Innovator", "Kamvas", "GT-", "Gaomon PD", "GM116HD", "GM156HD", "Cintiq", "Movink", "DTC-", "DTH-", "DTK-", "DTZ-", "UGEE UE", "VK1200", "VK2200PRO", "Artisul D16", "Artisul D22", "Artisul A1201", "Artisul A801", "BT-12HD"];
        LINEAS.iter().any(|l| self.nombre.contains(l))
    }

    /// Milímetros desde la esquina de arriba a la izquierda.
    pub fn lugar(&self, l: &Lapiz) -> (f32, f32) {
        (l.x as f32 / self.x * self.ancho, l.y as f32 / self.y * self.alto)
    }
}

pub fn modelos() -> &'static [Modelo] {
    static M: OnceLock<Vec<Modelo>> = OnceLock::new();
    M.get_or_init(|| serde_json::from_slice(include_bytes!("../../assets/tabletas.json")).expect("lista de tabletas válida"))
}

/// Marcas que solo hacen tabletas: se nombran aunque el modelo sea desconocido.
const FABRICANTES: &[(u16, &str)] = &[(0x056A, "Wacom"), (0x256C, "Huion"), (0x28BD, "XP-Pen"), (0x2FEB, "VEIKK"), (0x5543, "UC-Logic")];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Modo {
    /// Con presión e inclinación, para dibujar.
    #[default]
    Lapiz,
    /// Lleva el puntero al lugar tocado, sin presión.
    Mouse,
    /// Mueve el puntero como un mouse común.
    Relativo,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    /// La app reemplaza al programa de la marca.
    pub maneja: bool,
    pub modo: Modo,
    /// Centro, ancho y alto en milímetros. `None` es toda la tableta.
    pub area: Option<[f32; 4]>,
    /// Recorta el área para que un círculo salga redondo.
    pub proporcion: bool,
    /// Cuánto está girada la tableta, en sentido horario.
    pub giro: u16,
    /// Nombre de Windows de la pantalla; `*` son todas y `None`, la de la propia tableta o la principal.
    pub pantalla: Option<String>,
    /// Milímetros que se corre el puntero, para que salga justo bajo la punta.
    pub corregir: [f32; 2],
    pub suavizado: u8,
    pub curva: Curva,
    /// Píxeles por milímetro en el modo relativo.
    pub velocidad: f32,
    pub botones: BTreeMap<u8, Accion>,
    pub teclas: BTreeMap<u8, Accion>,
    /// Hacia un lado y hacia el otro.
    pub ruedas: BTreeMap<u8, [Accion; 2]>,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self { maneja: false, modo: Modo::Lapiz, area: None, proporcion: true, giro: 0, pantalla: None, corregir: [0.0; 2], suavizado: 0, curva: NORMAL, velocidad: 10.0, botones: Default::default(), teclas: Default::default(), ruedas: Default::default() }
    }
}

impl Ajustes {
    /// Lo que hace un botón del lápiz si no se cambió.
    pub fn de_fabrica(i: u8) -> Accion {
        match i {
            0 => Accion::Clic(2),
            1 => Accion::Clic(3),
            _ => Accion::Nada,
        }
    }

    fn boton(&self, i: u8) -> Accion {
        self.botones.get(&i).cloned().unwrap_or_else(|| Self::de_fabrica(i))
    }

    pub fn area(&self, m: &Modelo) -> [f32; 4] {
        self.area.unwrap_or([m.ancho / 2.0, m.alto / 2.0, m.ancho, m.alto])
    }

    /// El área que de verdad se usa, ya recortada a la forma de la pantalla.
    pub fn area_util(&self, m: &Modelo, pantalla: &Pantalla) -> [f32; 4] {
        let [x, y, mut w, mut h] = self.area(m);
        // Sobre su propia pantalla cada punto ya tiene su lugar: recortar lo correría.
        if self.proporcion && !m.con_pantalla() && pantalla.ancho > 0 && pantalla.alto > 0 {
            let r = pantalla.ancho as f32 / pantalla.alto as f32;
            let r = if self.giro % 180 == 90 { 1.0 / r } else { r };
            (w, h) = if w / h > r { (h * r, h) } else { (w, w / r) };
        }
        [x, y, w, h]
    }

    /// Lugar en la pantalla, en píxeles.
    fn ubicar(&self, m: &Modelo, l: &Lapiz, p: &Pantalla) -> (f32, f32) {
        let [cx, cy, w, h] = self.area_util(m, p);
        let (x, y) = m.lugar(l);
        let (dx, dy) = ((x + self.corregir[0] - cx) / w, (y + self.corregir[1] - cy) / h);
        let (u, v) = girar(self.giro, dx, dy);
        let t = |c: f32, desde: i32, largo: i32| desde as f32 + (c + 0.5).clamp(0.0, 1.0) * (largo - 1).max(0) as f32;
        (t(u, p.x, p.ancho), t(v, p.y, p.alto))
    }

    /// Qué parte de la pantalla (0 a 1) cae en cada esquina del área: arriba a la izquierda, arriba a la
    /// derecha, abajo a la derecha y abajo a la izquierda.
    pub fn esquinas(&self) -> [(f32, f32); 4] {
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(x, y)| girar(self.giro, x, y)).map(|(u, v)| (u + 0.5, v + 0.5))
    }

    /// De 0 a 1; `None` si no llega a tocar.
    pub fn fuerza(&self, cruda: u32, maxima: u32) -> Option<f32> {
        let p = (cruda as f32 / maxima.max(1) as f32).min(1.0);
        (cruda > 0 && p > self.curva[0][0].min(0.95)).then(|| seguir(&self.curva, p))
    }
}

/// Cuatro puntos de lo que se aprieta (0 a 1) a lo que recibe el programa: desde dónde toca, dos
/// intermedios y a fondo.
pub type Curva = [[f32; 2]; 4];

pub const NORMAL: Curva = [[0.01, 0.0], [0.34, 1.0 / 3.0], [0.67, 2.0 / 3.0], [1.0, 1.0]];
pub const CURVAS: [(&str, &str, Curva); 5] = [
    ("Normal", "Lo que se aprieta es lo que llega", NORMAL),
    ("Suave", "Alcanza con apretar poco", [[0.01, 0.0], [0.2, 0.42], [0.5, 0.78], [0.9, 1.0]]),
    ("Muy suave", "Para manos livianas o que se cansan", [[0.005, 0.05], [0.12, 0.5], [0.35, 0.85], [0.7, 1.0]]),
    ("Firme", "Hay que apretar más: más control en los trazos finos", [[0.02, 0.0], [0.45, 0.2], [0.75, 0.52], [1.0, 1.0]]),
    ("Contraste", "Finos muy finos y gruesos muy gruesos", [[0.02, 0.0], [0.35, 0.15], [0.65, 0.85], [0.95, 1.0]]),
];

/// Los puntos van de izquierda a derecha y nunca bajan.
pub fn ordenar(c: &mut Curva) {
    let mut antes = [0.0f32, 0.0];
    for (i, p) in c.iter_mut().enumerate() {
        let lugar = 0.02 * (3 - i) as f32;
        let desde = if i == 0 { 0.0 } else { antes[0] + 0.02 };
        let bien = |v: f32| if v.is_finite() { v } else { 0.0 };
        *p = [bien(p[0]).clamp(desde, 1.0 - lugar), bien(p[1]).clamp(antes[1], 1.0)];
        antes = *p;
    }
}

/// Pasa por los cuatro puntos sin ondular: si ellos no bajan, el trazo tampoco (Fritsch-Carlson).
pub fn seguir(c: &Curva, x: f32) -> f32 {
    let mut c = *c;
    ordenar(&mut c);
    if x <= c[0][0] {
        return c[0][1];
    }
    if x >= c[3][0] {
        return c[3][1];
    }
    let i = (0..3).rfind(|i| x >= c[*i][0]).unwrap_or(0);
    let sube = |i: usize| (c[i + 1][1] - c[i][1]) / (c[i + 1][0] - c[i][0]);
    let tangente = |i: usize| match i {
        0 => sube(0),
        3 => sube(2),
        _ if sube(i - 1) <= 0.0 || sube(i) <= 0.0 => 0.0,
        _ => 2.0 * sube(i - 1) * sube(i) / (sube(i - 1) + sube(i)),
    };
    let h = c[i + 1][0] - c[i][0];
    let t = (x - c[i][0]) / h;
    let (t2, t3) = (t * t, t * t * t);
    let y = (2.0 * t3 - 3.0 * t2 + 1.0) * c[i][1] + (t3 - 2.0 * t2 + t) * h * tangente(i) + (3.0 * t2 - 2.0 * t3) * c[i + 1][1] + (t3 - t2) * h * tangente(i + 1);
    y.clamp(c[i][1], c[i + 1][1])
}

/// De los ejes de la tableta a los de la pantalla.
fn girar(giro: u16, x: f32, y: f32) -> (f32, f32) {
    match giro {
        90 => (-y, x),
        180 => (-x, -y),
        270 => (y, -x),
        _ => (x, y),
    }
}

#[derive(Clone)]
pub struct Tableta {
    /// `None` si no se conoce el modelo.
    pub modelo: Option<&'static Modelo>,
    pub nombre: String,
    pub marca: String,
    pub manejada: bool,
    pub error: Option<String>,
    pub lapiz: Option<Lapiz>,
    pub teclas: u32,
    /// Hacia dónde giró cada rueda, sumando pasos.
    pub ruedas: [i32; 2],
    /// Partes USB que se ven, para el diagnóstico.
    pub partes: String,
    pub muestra: Muestra,
}

impl Tableta {
    fn nueva(modelo: Option<&'static Modelo>, nombre: &str, marca: &str) -> Self {
        Self { modelo, nombre: nombre.into(), marca: marca.into(), manejada: false, error: None, lapiz: None, teclas: 0, ruedas: [0; 2], partes: String::new(), muestra: Muestra::default() }
    }
}

/// Lo que mandó la tableta desde que se la maneja: la mayor presión cruda y un ejemplo de cada tipo de mensaje.
#[derive(Clone, Debug, Default)]
pub struct Muestra {
    pub mayor: u32,
    pub tipos: BTreeMap<[u8; 2], (u32, String)>,
}

impl Muestra {
    fn sumar(&mut self, d: &[u8], i: Option<&Informe>) {
        let p = i.and_then(|i| i.lapiz).map_or(0, |l| l.presion);
        let clave = [d.first().copied().unwrap_or(0), d.get(1).copied().unwrap_or(0)];
        if self.tipos.len() >= 24 && !self.tipos.contains_key(&clave) {
            return;
        }
        let t = self.tipos.entry(clave).or_default();
        t.0 = t.0.saturating_add(1);
        // De los mensajes del lápiz interesa el de más presión; de los demás, el primero.
        if t.1.is_empty() || p > self.mayor {
            t.1 = d.iter().take(20).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ");
        }
        self.mayor = self.mayor.max(p);
    }
}

#[derive(Default)]
pub struct Vista {
    pub lista: Vec<Tableta>,
    pub buscado: bool,
}

enum Orden {
    Ajustes(BTreeMap<String, Ajustes>),
    Activa(bool),
    Salir,
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
    hilo: Option<JoinHandle<()>>,
}

impl Control {
    pub fn iniciar(a: BTreeMap<String, Ajustes>, avisar: impl Fn() + Send + Sync + 'static) -> Self {
        let vista = Arc::new(Mutex::new(Vista::default()));
        let (tx, rx) = channel();
        let v = vista.clone();
        let hilo = Some(std::thread::spawn(move || trabajar(rx, v, a, Arc::new(avisar))));
        Self { vista, tx, hilo }
    }

    pub fn simulado(con: bool) -> Self {
        let mut lista = Vec::new();
        if con && let Some(m) = modelos().iter().find(|m| m.nombre == "XP-Pen Artist 12 (2nd Gen)").or(modelos().iter().find(|m| m.marca == "Huion" && m.teclas > 6)) {
            let lapiz = Lapiz { x: (m.x * 0.62) as u32, y: (m.y * 0.4) as u32, presion: m.presion * 6 / 10, botones: 1, borrador: false, inclinacion: (20, -12) };
            lista.push(Tableta { manejada: true, lapiz: Some(lapiz), teclas: 2, ..Tableta::nueva(Some(m), &m.nombre, &m.marca) });
            lista.push(Tableta::nueva(None, "Wacom PTK-000", "Wacom"));
        }
        Self { vista: Arc::new(Mutex::new(Vista { lista, buscado: true })), tx: channel().0, hilo: None }
    }

    pub fn ajustar(&self, a: &BTreeMap<String, Ajustes>) {
        let _ = self.tx.send(Orden::Ajustes(a.clone()));
    }

    /// Con la página a la vista se muestra lo que hace el lápiz.
    pub fn activa(&self, si: bool) {
        let _ = self.tx.send(Orden::Activa(si));
    }

    /// Suelta todo y espera a que termine.
    pub fn cerrar(&mut self) {
        let _ = self.tx.send(Orden::Salir);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        self.cerrar();
    }
}

/// Un aparato USB tal como lo describe Windows.
struct Hallado {
    ruta: std::ffi::CString,
    vid: u16,
    pid: u16,
    producto: String,
    entrada: u16,
    salida: u16,
}

/// Abre sin pedir permisos: alcanza para la descripción y no molesta a quien lo esté usando.
struct Asomado(HANDLE);

impl Asomado {
    fn nuevo(ruta: &std::ffi::CStr) -> Option<Self> {
        let r = HSTRING::from(ruta.to_str().ok()?);
        unsafe { CreateFileW(&r, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(Self)
    }

    /// Largos de los mensajes que manda y que recibe.
    fn largos(&self) -> Option<(u16, u16)> {
        unsafe {
            let mut d = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(self.0, &mut d) {
                return None;
            }
            let mut c = HIDP_CAPS::default();
            let r = HidP_GetCaps(d, &mut c);
            HidD_FreePreparsedData(d);
            (r == HIDP_STATUS_SUCCESS).then_some((c.InputReportByteLength, c.OutputReportByteLength))
        }
    }

    fn texto(&self, i: i32) -> Option<String> {
        let mut b = [0u16; 127];
        let bien = unsafe { HidD_GetIndexedString(self.0, i as u32, b.as_mut_ptr() as _, 252) };
        bien.then(|| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(126)]))
    }
}

impl Drop for Asomado {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Compara con una forma de `tabletas.json`: `#` es una cifra, `^` y `$` los bordes, y `!` niega.
fn coincide(forma: &str, t: &str) -> bool {
    if let Some(f) = forma.strip_prefix('!') {
        return !coincide(f, t);
    }
    let (f, inicio) = forma.strip_prefix('^').map_or((forma, false), |f| (f, true));
    let (f, fin) = f.strip_suffix('$').map_or((f, false), |f| (f, true));
    let (f, t): (Vec<char>, Vec<char>) = (f.chars().collect(), t.chars().collect());
    if f.len() > t.len() {
        return false;
    }
    (0..=t.len() - f.len()).any(|i| {
        let borde = (!inicio || i == 0) && (!fin || i + f.len() == t.len());
        borde && f.iter().zip(&t[i..]).all(|(a, b)| a == b || *a == '#' && b.is_ascii_digit())
    })
}

/// ¿Es esta la parte del aparato que describe? `texto` solo se consulta si todo lo demás coincide.
fn es(i: &Identidad, h: &Hallado, texto: &mut impl FnMut(&Hallado, i32) -> Option<String>) -> bool {
    let interfaz = |n: u8| h.ruta.to_string_lossy().to_lowercase().contains(&format!("&mi_{n:02x}"));
    (i.v, i.p) == (h.vid, h.pid)
        && (i.l == 0 || i.l == h.entrada)
        && (i.s == 0 || i.s == h.salida)
        && i.i.is_none_or(interfaz)
        && i.c.iter().all(|(n, formas)| texto(h, *n).is_some_and(|t| formas.iter().any(|f| coincide(f, &t))))
}

type Partes = Vec<(std::ffi::CString, &'static Identidad)>;

/// Tabletas conocidas, con las partes que hay que leer.
fn reconocer(l: &[Hallado], mut texto: impl FnMut(&Hallado, i32) -> Option<String>) -> Vec<(&'static Modelo, Partes)> {
    let mut r: Vec<(&'static Modelo, Partes)> = Vec::new();
    let mut tomados = HashSet::new();
    for m in modelos() {
        let Some((h, i)) = l.iter().filter(|h| !tomados.contains(&(h.vid, h.pid))).find_map(|h| m.lapiz.iter().find(|i| es(i, h, &mut texto)).map(|i| (h, i))) else { continue };
        let mut partes = vec![(h.ruta.clone(), i)];
        tomados.insert((h.vid, h.pid));
        if let Some((h, i)) = l.iter().find_map(|h| m.aparte.iter().find(|i| h.ruta != partes[0].0 && es(i, h, &mut texto)).map(|i| (h, i))) {
            partes.push((h.ruta.clone(), i));
        }
        r.push((m, partes));
    }
    r
}

/// Todo lo conectado que puede ser una tableta.
fn mirar(a: &Aparatos) -> Vec<(Tableta, Partes)> {
    static CONOCIDOS: OnceLock<HashSet<(u16, u16)>> = OnceLock::new();
    let conocidos = CONOCIDOS.get_or_init(|| modelos().iter().flat_map(|m| m.lapiz.iter().chain(&m.aparte)).map(|i| (i.v, i.p)).collect());
    let mut abiertos = BTreeMap::new();
    let mut l = Vec::new();
    let mut lapices = HashSet::new();
    for d in a.api.device_list() {
        let id = (d.vendor_id(), d.product_id());
        // Digitalizador o lápiz estándar de Windows.
        if d.usage_page() == 0x0D && matches!(d.usage(), 1 | 2) {
            lapices.insert(id);
        }
        if !conocidos.contains(&id) && !lapices.contains(&id) && !FABRICANTES.iter().any(|f| f.0 == id.0) {
            continue;
        }
        let Some(h) = Asomado::nuevo(d.path()) else { continue };
        let (entrada, salida) = h.largos().unwrap_or_default();
        l.push(Hallado { ruta: d.path().into(), vid: id.0, pid: id.1, producto: d.product_string().unwrap_or_default().trim().into(), entrada, salida });
        abiertos.insert(d.path().to_owned(), h);
    }
    let mut leidos: BTreeMap<(std::ffi::CString, i32), Option<String>> = BTreeMap::new();
    let conocidas = reconocer(&l, |h, i| leidos.entry((h.ruta.clone(), i)).or_insert_with(|| abiertos.get(&h.ruta)?.texto(i)).clone());
    let mut ya: HashSet<(u16, u16)> = conocidas.iter().flat_map(|c| &c.1).map(|(_, i)| (i.v, i.p)).collect();
    let partes = |v: u16, p: u16| {
        let l: Vec<String> = l.iter().filter(|h| (h.vid, h.pid) == (v, p)).map(|h| format!("{v:04X}:{p:04X} «{}» {}/{}", h.producto, h.entrada, h.salida)).collect();
        l.join(", ")
    };
    let mut r: Vec<_> = conocidas.into_iter().map(|(m, p)| (Tableta { partes: partes(p[0].1.v, p[0].1.p), ..Tableta::nueva(Some(m), &m.nombre, &m.marca) }, p)).collect();
    for h in &l {
        let marca = FABRICANTES.iter().find(|f| f.0 == h.vid).map(|f| f.1);
        if (marca.is_none() && !lapices.contains(&(h.vid, h.pid))) || !ya.insert((h.vid, h.pid)) {
            continue;
        }
        let n = match (marca, h.producto.as_str()) {
            (Some(m), "") => format!("Tableta {m}"),
            (Some(m), p) if !p.to_lowercase().contains(&m.to_lowercase()) => format!("{m} {p}"),
            (None, "") => "Lápiz o tableta genérica".into(),
            (_, p) => p.into(),
        };
        r.push((Tableta { partes: partes(h.vid, h.pid), ..Tableta::nueva(None, &n, marca.unwrap_or_default()) }, Vec::new()));
    }
    r
}

/// Lo que comparten los hilos que leen una tableta.
struct Motor {
    m: &'static Modelo,
    a: Ajustes,
    salida: Salida,
    pantalla: Pantalla,
    vista: Lapiz,
    dentro: bool,
    /// Puntero ya suavizado, y lugar anterior del lápiz en milímetros.
    lugar: Option<(f32, f32)>,
    antes: Option<(f32, f32)>,
    botones: u8,
    teclas: u32,
    ruedas: [i32; 2],
    anillo: Option<i32>,
    resto: i32,
    visto: Instant,
    medida: Instant,
    muestra: Muestra,
}

/// Números con los que cada botón pide su acción: lejos de los del mouse.
const BOTON: u8 = 100;
const TECLA: u8 = 110;
const RUEDA: u8 = 150;

fn accion(id: u8, a: Option<&Accion>) {
    crate::teclas::propio(id, a);
}

impl Motor {
    fn nuevo(m: &'static Modelo, a: Ajustes) -> Self {
        let pantalla = elegida(m, a.pantalla.as_deref(), &pantallas());
        let ya = Instant::now();
        Self { m, a, salida: Salida::default(), pantalla, vista: Lapiz::default(), dentro: false, lugar: None, antes: None, botones: 0, teclas: 0, ruedas: [0; 2], anillo: None, resto: 0, visto: ya, medida: ya, muestra: Muestra::default() }
    }

    fn recibir(&mut self, i: Informe) {
        if let Some(l) = i.lapiz {
            self.visto = Instant::now();
            self.mover(l);
        }
        if i.fuera {
            self.alejar();
        }
        if let Some(t) = i.teclas {
            self.apretar_teclas(t);
        }
        for (n, p) in i.pasos.into_iter().enumerate() {
            self.girar_rueda(n, p.clamp(-8, 8));
        }
        if let Some(a) = i.anillo {
            self.tocar_anillo(a);
        }
    }

    fn mover(&mut self, l: Lapiz) {
        let fuerza = self.a.fuerza(l.presion, self.m.presion);
        // En el modo lápiz, el clic derecho es el botón lateral que entienden los programas de dibujo.
        let lateral = |s: &Self, b: u8| s.a.modo == Modo::Lapiz && s.a.boton(b) == Accion::Clic(2);
        for b in 0..self.m.botones.clamp(1, 8) {
            let (ya, era) = (l.botones >> b & 1 != 0, self.botones >> b & 1 != 0);
            if ya != era && !lateral(self, b) && self.a.boton(b) != Accion::Borrador {
                accion(BOTON + b, ya.then(|| self.a.boton(b)).as_ref());
            }
        }
        let barril = (0..8).any(|b| l.botones >> b & 1 != 0 && lateral(self, b));
        let borra = l.borrador || (0..8).any(|b| l.botones >> b & 1 != 0 && self.a.boton(b) == Accion::Borrador);
        self.botones = l.botones;
        self.vista = l;
        self.dentro = true;
        if self.a.modo == Modo::Relativo {
            let mm = self.m.lugar(&l);
            let d = self.antes.map_or((0.0, 0.0), |a| girar(self.a.giro, mm.0 - a.0, mm.1 - a.1));
            self.antes = Some(mm);
            self.salida.relativo(d.0 * self.a.velocidad, d.1 * self.a.velocidad, fuerza.is_some());
            return;
        }
        let nuevo = self.a.ubicar(self.m, &l, &self.pantalla);
        let k = 1.0 - self.a.suavizado.min(100) as f32 * 0.009;
        let p = self.lugar.map_or(nuevo, |a| (a.0 + (nuevo.0 - a.0) * k, a.1 + (nuevo.1 - a.1) * k));
        self.lugar = Some(p);
        if self.a.modo == Modo::Mouse {
            self.salida.absoluto(p, fuerza.is_some());
        } else {
            let (x, y) = girar(self.a.giro, l.inclinacion.0 as f32, l.inclinacion.1 as f32);
            self.salida.lapiz(p, fuerza, (x as i32, y as i32), barril, borra);
        }
    }

    fn alejar(&mut self) {
        for b in 0..8 {
            if self.botones >> b & 1 != 0 {
                accion(BOTON + b, None);
            }
        }
        self.botones = 0;
        self.dentro = false;
        (self.lugar, self.antes) = (None, None);
        self.salida.soltar();
    }

    fn apretar_teclas(&mut self, t: u32) {
        let t = t & ((1u64 << self.m.teclas.min(32)) - 1) as u32;
        for k in 0..self.m.teclas.min(32) {
            let (ya, era) = (t >> k & 1 != 0, self.teclas >> k & 1 != 0);
            if ya != era {
                accion(TECLA + k, self.a.teclas.get(&k).filter(|_| ya));
            }
        }
        self.teclas = t;
    }

    fn girar_rueda(&mut self, n: usize, pasos: i32) {
        self.ruedas[n] = self.ruedas[n].wrapping_add(pasos);
        let Some(a) = self.a.ruedas.get(&(n as u8)) else { return };
        for _ in 0..pasos.abs() {
            let id = RUEDA + n as u8;
            accion(id, Some(&a[(pasos < 0) as usize]));
            accion(id, None);
        }
    }

    /// El dedo da la vuelta: cada tramo del anillo cuenta como un paso.
    fn tocar_anillo(&mut self, dedo: Option<u8>) {
        let Some(d) = dedo.map(i32::from) else {
            (self.anillo, self.resto) = (None, 0);
            return;
        };
        let vuelta = self.m.ruedas.first().copied().unwrap_or(0).max(d as u32) as i32 + 1;
        if let Some(a) = self.anillo {
            let mut p = (d - a).rem_euclid(vuelta);
            if p > vuelta / 2 {
                p -= vuelta;
            }
            self.resto += p;
            let tramo = (vuelta / 18).max(1);
            let pasos = self.resto / tramo;
            self.resto -= pasos * tramo;
            self.girar_rueda(0, pasos.clamp(-8, 8));
        }
        self.anillo = Some(d);
    }

    /// Sin mensajes nuevos: mantiene el lápiz donde está o lo da por alejado.
    fn reposar(&mut self) {
        if self.medida.elapsed() > Duration::from_secs(2) {
            self.medida = Instant::now();
            self.pantalla = elegida(self.m, self.a.pantalla.as_deref(), &pantallas());
        }
        if !self.dentro {
            return;
        }
        let limite = if self.vista.presion > 0 { 2000 } else { 300 };
        if self.visto.elapsed() > Duration::from_millis(limite) {
            self.alejar();
        } else {
            self.salida.repetir();
        }
    }

    fn soltar_todo(&mut self) {
        self.alejar();
        self.apretar_teclas(0);
    }

    fn cambiar(&mut self, a: Ajustes) {
        self.soltar_todo();
        self.pantalla = elegida(self.m, a.pantalla.as_deref(), &pantallas());
        self.a = a;
    }
}

/// Una tableta que la app está manejando.
struct Manejada {
    nombre: String,
    motor: Arc<Mutex<Motor>>,
    parar: Arc<AtomicBool>,
    hilos: Vec<JoinHandle<()>>,
}

impl Manejada {
    fn abrir(api: &hidapi::HidApi, m: &'static Modelo, partes: &Partes, a: &Ajustes, activa: &Arc<AtomicBool>, avisar: &Arc<dyn Fn() + Send + Sync>) -> Result<Self, String> {
        let ocupada = |_| "No se pudo abrir. Cierra el programa de su marca y vuelve a conectarla.".to_string();
        let mut abiertos = Vec::new();
        for (ruta, i) in partes {
            let largo = Asomado::nuevo(ruta).and_then(|a| a.largos()).map_or(64, |l| l.0 as usize);
            let d = api.open_path(ruta).map_err(ocupada)?;
            preparar(&d, m, i).map_err(|e| format!("La tableta no aceptó el cambio de modo: {e}"))?;
            abiertos.push((d, *i, largo));
        }
        let motor = Arc::new(Mutex::new(Motor::nuevo(m, a.clone())));
        let parar = Arc::new(AtomicBool::new(false));
        let hilos = abiertos
            .into_iter()
            .enumerate()
            .map(|(n, (d, i, largo))| {
                let (motor, parar, activa, avisar) = (motor.clone(), parar.clone(), activa.clone(), avisar.clone());
                std::thread::spawn(move || leer(d, i, largo, n == 0, &motor, &parar, &activa, &*avisar))
            })
            .collect();
        Ok(Self { nombre: m.nombre.clone(), motor, parar, hilos })
    }

    fn viva(&self) -> bool {
        self.hilos.iter().all(|h| !h.is_finished())
    }

    fn cerrar(self) {
        self.parar.store(true, Ordering::Relaxed);
        for h in self.hilos {
            let _ = h.join();
        }
        self.motor.lock().unwrap().soltar_todo();
    }
}

/// Le pide a la tableta que use sus mensajes completos en vez de los de un mouse.
fn preparar(d: &HidDevice, m: &Modelo, i: &Identidad) -> hidapi::HidResult<()> {
    for n in &i.a {
        // Pedir este texto es lo que activa el modo; algunas no contestan nada útil.
        let _ = d.get_indexed_string(*n);
    }
    if !i.g.is_empty() {
        std::thread::sleep(Duration::from_millis(m.e));
    }
    for g in &i.g {
        d.send_feature_report(g)?;
    }
    for o in &i.o {
        d.write(o)?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn leer(d: HidDevice, i: &Identidad, largo: usize, principal: bool, motor: &Mutex<Motor>, parar: &AtomicBool, activa: &AtomicBool, avisar: &(dyn Fn() + Send + Sync)) {
    salida::medidas_reales();
    let mut memoria = Memoria::default();
    let mut b = [0u8; 1024];
    let mut dibujado = Instant::now();
    while !parar.load(Ordering::Relaxed) {
        // El primer lugar queda libre: si el mensaje no lleva número, hidapi le quita el cero.
        let n = match d.read_timeout(&mut b[1..], 20) {
            Ok(n) => n,
            Err(_) => return,
        };
        let mut m = motor.lock().unwrap();
        if n == 0 {
            if principal {
                m.reposar();
            }
            continue;
        }
        b[0] = 0;
        let datos = if n + 1 == largo { &b[..=n] } else { &b[1..=n] };
        let datos = if i.salta { &datos[1..] } else { datos };
        let r = informes::leer(&i.familia, datos, &mut memoria);
        m.muestra.sumar(datos, r.as_ref());
        if let Some(r) = r {
            m.recibir(r);
        }
        drop(m);
        if activa.load(Ordering::Relaxed) && dibujado.elapsed() > Duration::from_millis(16) {
            dibujado = Instant::now();
            avisar();
        }
    }
}

fn trabajar(rx: Receiver<Orden>, vista: Arc<Mutex<Vista>>, mut ajustes: BTreeMap<String, Ajustes>, avisar: Arc<dyn Fn() + Send + Sync>) {
    salida::medidas_reales();
    let Ok(mut aparatos) = Aparatos::nuevo() else { return };
    let activa = Arc::new(AtomicBool::new(false));
    let mut halladas = mirar(&aparatos);
    let mut puestas: Vec<Manejada> = Vec::new();
    let mut errores: BTreeMap<String, String> = BTreeMap::new();
    loop {
        if aparatos.renovar().unwrap_or(false) {
            halladas = mirar(&aparatos);
            errores.clear();
        }
        let quiere = |n: &str| ajustes.get(n).is_some_and(|a| a.maneja) && halladas.iter().any(|h| h.0.nombre == n && !h.1.is_empty());
        for i in (0..puestas.len()).rev() {
            if !quiere(&puestas[i].nombre) || !puestas[i].viva() {
                puestas.remove(i).cerrar();
            }
        }
        for (t, partes) in &halladas {
            let Some(m) = t.modelo else { continue };
            if !quiere(&t.nombre) || puestas.iter().any(|p| p.nombre == t.nombre) || errores.contains_key(&t.nombre) {
                continue;
            }
            match Manejada::abrir(&aparatos.api, m, partes, &ajustes[&t.nombre], &activa, &avisar) {
                Ok(p) => puestas.push(p),
                Err(e) => drop(errores.insert(t.nombre.clone(), e)),
            }
        }
        let ver = activa.load(Ordering::Relaxed);
        let cambio = {
            let mut v = vista.lock().unwrap();
            let resumen = |v: &Vista| (v.buscado, v.lista.iter().map(|t| (t.nombre.clone(), t.manejada, t.error.clone())).collect::<Vec<_>>());
            let antes = resumen(&v);
            v.buscado = true;
            v.lista = halladas.iter().map(|h| h.0.clone()).collect();
            for t in &mut v.lista {
                t.error = errores.get(&t.nombre).cloned();
                if let Some(p) = puestas.iter().find(|p| p.nombre == t.nombre) {
                    let m = p.motor.lock().unwrap();
                    (t.manejada, t.lapiz, t.teclas, t.ruedas) = (true, m.dentro.then_some(m.vista), m.teclas, m.ruedas);
                    if ver {
                        t.muestra = m.muestra.clone();
                    }
                }
            }
            resumen(&v) != antes
        };
        // Sin novedades no se redibuja la ventana.
        if cambio || (ver && !puestas.is_empty()) {
            avisar();
        }
        // A la vista y manejada, se actualiza lo que se muestra; si no, solo se mira si cambió lo conectado.
        let espera = if ver && !puestas.is_empty() { 30 } else { 2000 };
        let mut o = rx.recv_timeout(Duration::from_millis(espera));
        loop {
            match o {
                Ok(Orden::Ajustes(a)) => {
                    for p in &puestas {
                        if let Some(n) = a.get(&p.nombre).filter(|n| ajustes.get(&p.nombre) != Some(n)) {
                            p.motor.lock().unwrap().cambiar(n.clone());
                        }
                    }
                    // Volver a marcarla es pedir que se intente de nuevo.
                    errores.retain(|n, _| a.get(n) == ajustes.get(n));
                    ajustes = a;
                }
                Ok(Orden::Activa(si)) => activa.store(si, Ordering::Relaxed),
                Ok(Orden::Salir) | Err(RecvTimeoutError::Disconnected) => {
                    puestas.into_iter().for_each(Manejada::cerrar);
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            match rx.try_recv() {
                Ok(x) => o = Ok(x),
                Err(_) => break,
            }
        }
    }
}

/// Los programas que piden la presión a la manera antigua (WinTab) usan este archivo, que deja el controlador de la marca.
pub fn hay_wintab() -> bool {
    std::env::var_os("SystemRoot").is_some_and(|r| PathBuf::from(r).join(r"System32\Wintab32.dll").exists())
}

/// Programas de tabletas instalados, según el menú Inicio.
pub fn programas() -> Vec<(String, PathBuf)> {
    const PISTAS: &[&str] = &["wacom", "bamboo", "huion", "xp-pen", "xppen", "pentablet", "pen tablet", "gaomon", "veikk", "ugee", "xencelabs", "artisul", "parblo", "opentabletdriver"];
    fn recorrer(c: PathBuf, hondo: u8, r: &mut Vec<(String, PathBuf)>) {
        for e in std::fs::read_dir(c).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if hondo < 3 {
                    recorrer(p, hondo + 1, r);
                }
                continue;
            }
            let n = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let bajo = n.to_lowercase();
            let sobra = ["uninstall", "desinstalar", "help", "ayuda", "manual", "readme"].iter().any(|s| bajo.contains(s));
            if p.extension().is_some_and(|x| x == "lnk") && !sobra && PISTAS.iter().any(|x| bajo.contains(x)) && r.iter().all(|x| x.0 != n) {
                r.push((n, p));
            }
        }
    }
    let mut r = Vec::new();
    for v in ["ProgramData", "APPDATA"] {
        if let Some(c) = std::env::var_os(v) {
            recorrer(PathBuf::from(c).join(r"Microsoft\Windows\Start Menu\Programs"), 0, &mut r);
        }
    }
    r
}

/// Páginas oficiales de controladores.
pub const DESCARGAS: &[(&str, &str)] = &[
    ("Wacom", "https://www.wacom.com/support/product-support/drivers"),
    ("Huion", "https://www.huion.com/download"),
    ("XP-Pen", "https://www.xp-pen.com/download"),
    ("Gaomon", "https://download.gaomon.net/"),
    ("VEIKK", "https://veikk.com/pages/download"),
    ("UGEE", "https://www.ugee.com/download"),
    ("Xencelabs", "https://www.xencelabs.com/us/support/download-drivers"),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(n: &str) -> &'static Modelo {
        modelos().iter().find(|m| m.nombre == n).unwrap()
    }

    #[test]
    fn formas() {
        assert!(coincide("OEM16_T206_######$", "OEM16_T206_220114") && !coincide("OEM16_T206_######$", "OEM16_T206_22011"));
        assert!(coincide("^ARTISUL D16$", "ARTISUL D16") && !coincide("^ARTISUL D16$", "ARTISUL D16 Pro"));
        assert!(!coincide("!^202#-##-##", "2021-03-04") && coincide("!^202#-##-##", "HUION"));
        assert!(coincide("T17", "HUION_T17b_190222"));
    }

    #[test]
    fn lista_completa() {
        assert!(modelos().len() > 350);
        for m in modelos() {
            assert!(m.ancho > 0.0 && m.alto > 0.0 && m.x > 0.0 && m.y > 0.0 && m.presion > 0 && !m.lapiz.is_empty(), "{}", m.nombre);
            assert!(m.teclas <= 32 && m.botones <= 8 && m.ruedas.len() <= 2, "{}", m.nombre);
        }
        for m in ["Wacom", "Huion", "XP-Pen", "Gaomon", "VEIKK", "Parblo", "UGEE", "Xencelabs", "Genius"] {
            assert!(modelos().iter().any(|x| x.marca == m), "{m}");
        }
    }

    /// Cada modelo, presentado tal como se describe, se reconoce como él o como otro igual.
    #[test]
    fn se_reconocen_solos() {
        for m in modelos() {
            for i in &m.lapiz {
                let ruta = std::ffi::CString::new(format!(r"\\?\hid#vid_{:04x}&pid_{:04x}&mi_{:02x}#x", i.v, i.p, i.i.unwrap_or(0))).unwrap();
                let h = Hallado { ruta, vid: i.v, pid: i.p, producto: String::new(), entrada: i.l, salida: i.s };
                let ejemplo = |f: &str| if f.starts_with('!') { "HUION".to_string() } else { f.trim_start_matches('^').trim_end_matches('$').replace('#', "1") };
                let r = reconocer(&[h], |_, n| i.c.iter().find(|c| c.0 == n).map(|c| ejemplo(&c.1[0])));
                assert_eq!(r.len(), 1, "{}", m.nombre);
                assert!(r[0].0.nombre == m.nombre || r[0].0.marca == m.marca || r[0].0.lapiz.iter().any(|x| x.familia == i.familia), "{} sale como {}", m.nombre, r[0].0.nombre);
            }
        }
        assert!(reconocer(&[Hallado { ruta: c"x".into(), vid: 1, pid: 2, producto: String::new(), entrada: 8, salida: 0 }], |_, _| None).is_empty());
    }

    /// Los mensajes de una Artist 12 de 2.ª generación, con su pantalla a la derecha de la principal.
    #[test]
    fn artist_12_segunda_generacion() {
        let m = de("XP-Pen Artist 12 (2nd Gen)");
        assert!(m.con_pantalla() && de("Huion Kamvas 13").con_pantalla() && !de("XP-Pen Deco 01 V2").con_pantalla() && !de("Huion H610 Pro V2").con_pantalla());
        let p = Pantalla { nombre: "2".into(), x: 1920, y: 0, ancho: 1920, alto: 1080, principal: false, mm: (263, 148) };
        let mut v = informes::Memoria::default();
        let mut leer = |d: [u8; 12]| informes::leer(&m.lapiz[0].familia, &d, &mut v).unwrap();
        // Abajo a la derecha, a fondo, con el primer botón e inclinada.
        let l = leer([2, 0xA3, 0x9E, 0xCD, 0xB0, 0x73, 0xFF, 0x3F, 10, 0xEC, 0, 0]).lapiz.unwrap();
        assert_eq!((l.presion, l.botones, l.inclinacion), (m.presion, 1, (10, -20)));
        let a = Ajustes::default();
        let (x, y) = a.ubicar(m, &l, &p);
        assert!((x - 3840.0).abs() <= 2.0 && (y - 1080.0).abs() <= 2.0, "{x} {y}");
        let l = leer([2, 0xA0, 0, 0, 0, 0, 0, 0x20, 0, 0, 0, 0]).lapiz.unwrap();
        let (x, y) = a.ubicar(m, &l, &p);
        assert!(l.presion == 0 && (x - 1920.0).abs() <= 2.0 && y.abs() <= 2.0, "{x} {y}");
        // Un milímetro de corrección son unos 7 píxeles, y no hay recorte aunque la imagen sea 16:10.
        let c = Ajustes { corregir: [1.0, 0.0], ..a.clone() };
        assert!((c.ubicar(m, &l, &p).0 - x - 7.3).abs() < 0.2);
        assert_eq!(a.area_util(m, &Pantalla { alto: 1200, ..p.clone() }), a.area(m));
        // Su pantalla se encuentra sola.
        let monitor = Pantalla { nombre: "1".into(), x: 0, principal: true, mm: (527, 296), ..p.clone() };
        let tercera = Pantalla { nombre: "3".into(), x: 3840, mm: (598, 336), ..p.clone() };
        let cual = |m, n, l: &[Pantalla]| elegida(m, n, l).nombre;
        let tres = [monitor.clone(), tercera.clone(), p.clone()];
        assert_eq!((cual(m, None, &tres), cual(m, Some("3"), &tres), cual(m, Some("9"), &tres)), ("2".into(), "3".into(), "2".into()));
        assert_eq!(cual(de("Huion H610 Pro V2"), None, &tres), "1");
        // Girada, con un notebook del mismo tamaño, sin medida, y como única o principal.
        assert_eq!(cual(m, None, &[monitor.clone(), tercera.clone(), Pantalla { mm: (148, 263), ..p.clone() }]), "2");
        assert_eq!(cual(m, None, &[Pantalla { mm: (263, 148), ..monitor.clone() }, p.clone()]), "2");
        assert_eq!(cual(m, None, &[monitor.clone(), Pantalla { mm: (0, 0), ..p.clone() }]), "2");
        assert_eq!(cual(m, None, &[Pantalla { principal: true, ..p.clone() }, Pantalla { principal: false, ..monitor.clone() }]), "2");
        assert_eq!(propia(m, &[monitor, tercera.clone(), Pantalla { mm: (0, 0), ..p.clone() }]), None);
        assert_eq!(leer([2, 0xF0, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0]).teclas, Some(0x80));
        assert!(leer([2, 0xC0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).fuera);
    }

    #[test]
    fn muestra_de_mensajes() {
        let (mut m, mut v) = (Muestra::default(), informes::Memoria::default());
        for d in [[2, 0xA0, 0, 0, 0, 0, 0, 0x20, 0, 0, 0, 0], [2, 0xA1, 0, 0, 0, 0, 9, 0x20, 0, 0, 0, 0], [2, 0xA1, 0, 0, 0, 0, 5, 0x20, 0, 0, 0, 0], [2, 0xF2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]] {
            let r = informes::leer("XP_PenOffsetPressure", &d, &mut v);
            m.sumar(&d, r.as_ref());
        }
        assert_eq!((m.mayor, m.tipos.len(), m.tipos[&[2, 0xA1]].0), (9, 3, 2));
        assert_eq!(m.tipos[&[2, 0xA1]].1, "02 A1 00 00 00 00 09 20 00 00 00 00");
        (0..200).for_each(|k| m.sumar(&[k, 0], None));
        assert_eq!(m.tipos.len(), 24);
    }

    #[test]
    fn del_papel_a_la_pantalla() {
        let m = de("Wacom CTL-472");
        let p = Pantalla { nombre: String::new(), x: 100, y: 50, ancho: 1921, alto: 1081, principal: true, mm: (0, 0) };
        let mut a = Ajustes { proporcion: false, ..Default::default() };
        let en = |x: f32, y: f32| Lapiz { x: (m.x * x) as u32, y: (m.y * y) as u32, ..Default::default() };
        let cerca = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1.0 && (a.1 - b.1).abs() < 1.0;
        assert!(cerca(a.ubicar(m, &en(0.0, 0.0), &p), (100.0, 50.0)));
        assert!(cerca(a.ubicar(m, &en(1.0, 1.0), &p), (2020.0, 1130.0)));
        assert!(cerca(a.ubicar(m, &en(0.5, 0.5), &p), (1060.0, 590.0)));
        // Girada un cuarto de vuelta, su esquina de arriba a la izquierda queda arriba a la derecha.
        a.giro = 90;
        assert!(cerca(a.ubicar(m, &en(0.0, 0.0), &p), (2020.0, 50.0)));
        a.giro = 270;
        assert!(cerca(a.ubicar(m, &en(0.0, 0.0), &p), (100.0, 1130.0)));
        // Con proporción, un milímetro vale lo mismo a lo ancho que a lo alto.
        a = Ajustes::default();
        for giro in [0, 90, 180, 270] {
            // La imagen de cada esquina es la que toca el lápiz ahí.
            let g = Ajustes { giro, proporcion: false, ..Default::default() };
            for ((lx, ly), (u, v)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().zip(g.esquinas()) {
                let l = Lapiz { x: (m.x * lx) as u32, y: (m.y * ly) as u32, ..Default::default() };
                let (x, y) = g.ubicar(m, &l, &p);
                assert!((x - 100.0 - u * 1920.0).abs() < 1.0 && (y - 50.0 - v * 1080.0).abs() < 1.0, "{giro}: {x} {y} {u} {v}");
            }
        }
        for giro in [0, 90] {
            a.giro = giro;
            let [_, _, w, h] = a.area_util(m, &p);
            let r = if giro == 0 { w / h } else { h / w };
            assert!((r - 1921.0 / 1081.0).abs() < 0.001 && w <= m.ancho + 0.01 && h <= m.alto + 0.01);
        }
    }

    #[test]
    fn presion() {
        let mut a = Ajustes::default();
        assert_eq!((a.fuerza(0, 8191), a.fuerza(8191, 8191), a.fuerza(80, 8191)), (None, Some(1.0), None));
        // La normal es una recta desde donde empieza a tocar.
        assert!((0..=100).all(|k| (seguir(&NORMAL, k as f32 / 100.0) - ((k as f32 / 100.0 - 0.01) / 0.99).max(0.0)).abs() < 0.001));
        a.curva[0][0] = 0.5;
        assert_eq!(a.fuerza(4000, 8191), None);
        let mut raras = CURVAS.map(|c| c.2).to_vec();
        raras.extend([[[0.0, 0.0], [0.1, 0.9], [0.2, 0.9], [1.0, 1.0]], [[0.9, 1.0], [0.1, 0.0], [f32::NAN, 5.0], [-1.0, 0.2]], [[1.0, 1.0]; 4]]);
        for c in raras {
            let v: Vec<f32> = (0..=1000).map(|k| seguir(&c, k as f32 / 1000.0)).collect();
            assert!(v.iter().all(|y| (0.0..=1.0).contains(y)) && v.windows(2).all(|w| w[1] >= w[0] - 1e-5), "{c:?}");
        }
        // Los puntos se respetan, y lo elegido queda por encima o por debajo de la normal.
        for (n, _, c) in CURVAS {
            let mut o = c;
            ordenar(&mut o);
            assert_eq!(o, c, "{n}");
            assert!(c.iter().all(|p| (seguir(&c, p[0]) - p[1]).abs() < 0.001), "{n}");
        }
        assert!(seguir(&CURVAS[1].2, 0.3) > 0.5 && seguir(&CURVAS[3].2, 0.3) < 0.15);
    }

    #[test]
    fn anillo_por_vueltas() {
        let m = modelos().iter().find(|m| m.ruedas.first() == Some(&71)).unwrap();
        let mut t = Motor::nuevo(m, Ajustes::default());
        for d in [70, 71, 0, 1, 2] {
            t.tocar_anillo(Some(d));
        }
        // Cuatro lugares hacia adelante, cruzando el cero: un paso.
        assert_eq!(t.ruedas[0], 1);
        t.tocar_anillo(None);
        t.tocar_anillo(Some(40));
        assert_eq!(t.ruedas[0], 1);
        for d in [36, 32] {
            t.tocar_anillo(Some(d));
        }
        assert_eq!(t.ruedas[0], -1);
    }

    /// Solo mira lo conectado; no le escribe a nada.
    #[test]
    #[ignore]
    fn ver_conectadas() {
        for (t, p) in mirar(&Aparatos::nuevo().unwrap()) {
            println!("{} ({}) {} partes", t.nombre, t.marca, p.len());
        }
        println!("{:?}\n{:?}", programas(), pantallas());
    }
}
