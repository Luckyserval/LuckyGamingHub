//! Auriculares conectados, de cualquier marca. Los A50 tienen su propio módulo.
//!
//! De los Logitech se lee la batería y se ajusta cuánto se oye la propia voz, con los mensajes
//! que documenta HeadsetControl (https://github.com/Sapd/HeadsetControl). El código es propio.
//! A los demás no se les manda nada: solo se los nombra.

use crate::aparatos::Aparatos;
use hidapi::HidApi;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LOGITECH: u16 = 0x046D;
const ASTRO: u16 = 0x9886;
const A50: u16 = 0x002C;
/// Cada cuánto se lee la batería, y cada cuánto se mira si se conectó o desconectó algo.
const CADA: Duration = Duration::from_secs(60);
const MIRAR: Duration = Duration::from_secs(8);

struct Modelo {
    pids: &'static [u16],
    nombre: &'static str,
    /// Página HID por la que contesta, y la del nivel de la propia voz.
    paginas: [u16; 2],
    /// Pedido de batería, si tiene.
    bateria: Option<[u8; 2]>,
    /// (milivoltios, porcentaje), de mayor a menor.
    curva: &'static [(u16, u8)],
    voz: &'static [u8],
    /// Valor más bajo y más alto de la propia voz.
    rango: (u8, u8),
}

const G633: Modelo = Modelo {
    pids: &[0x0A5C],
    nombre: "G633",
    paginas: [0xFF43; 2],
    bateria: Some([0x08, 0x0A]),
    curva: &[(4100, 100), (3950, 80), (3850, 60), (3750, 40), (3650, 20), (3500, 10), (3300, 5), (3150, 0)],
    voz: &[0x07, 0x1A],
    rango: (0, 100),
};
const PRO: Modelo = Modelo {
    pids: &[0x0AA7],
    nombre: "G PRO",
    bateria: Some([0x06, 0x0D]),
    curva: &[(4150, 100), (3830, 50), (3780, 30), (3740, 20), (3670, 5), (3320, 0)],
    voz: &[0x05, 0x1A],
    ..G633
};

const MODELOS: &[Modelo] = &[
    Modelo { pids: &[0x0A5C], ..G633 },
    Modelo { pids: &[0x0A89], nombre: "G635", ..G633 },
    Modelo { pids: &[0x0A5B], nombre: "G933", ..G633 },
    Modelo { pids: &[0x0A87], nombre: "G935", ..G633 },
    Modelo { pids: &[0x0AB5, 0x0AFE, 0x0B1F], nombre: "G733", ..G633 },
    PRO,
    Modelo { pids: &[0x0AAA, 0x0ABA], nombre: "G PRO X", ..PRO },
    Modelo { pids: &[0x0AFB, 0x0AFC], nombre: "G PRO X 2", ..PRO },
    Modelo {
        pids: &[0x0A66],
        nombre: "G533",
        paginas: [0xFF43, 0xFF00],
        bateria: Some([0x07, 0x01]),
        curva: &[(4200, 100), (3850, 50), (3790, 30), (3750, 20), (3680, 5), (3330, 0)],
        voz: &[0x04, 0x0E, 0xFF, 0x05, 0x01, 0x04, 0x00],
        rango: (200, 255),
    },
    Modelo {
        pids: &[0x0AC4],
        nombre: "G535",
        paginas: [0x000C; 2],
        bateria: Some([0x05, 0x0D]),
        curva: &[(4175, 100), (3817, 50), (3766, 30), (3730, 20), (3664, 5), (3310, 0)],
        voz: &[0x04, 0x1D],
        rango: (0, 100),
    },
    Modelo { pids: &[0x0A9B, 0x0A9C, 0x0A6D], nombre: "G432", bateria: None, voz: &[0x05, 0x1E], ..G633 },
];

fn porcentaje(curva: &[(u16, u8)], mv: u16) -> Option<u8> {
    if mv < curva.last()?.0 {
        return None;
    }
    if mv >= curva[0].0 {
        return Some(100);
    }
    let i = curva.iter().position(|p| mv >= p.0)?;
    let ((a, pa), (b, pb)) = (curva[i], curva[i - 1]);
    Some(pa + ((mv - a) as u32 * (pb - pa) as u32 / (b - a) as u32) as u8)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Auricular {
    pub nombre: String,
    /// Porcentaje y si está cargando.
    pub bateria: Option<(u8, bool)>,
    /// Tiene batería, pero ahora no contesta.
    pub apagado: bool,
    /// Se puede ajustar cuánto se oye la propia voz.
    pub voz: bool,
    /// Se maneja en las páginas de los A50.
    pub a50: bool,
}

impl Auricular {
    fn solo(nombre: String) -> Self {
        Self { nombre, bateria: None, apagado: false, voz: false, a50: false }
    }
}

fn paquete(orden: &[u8]) -> [u8; 20] {
    let mut m = [0; 20];
    m[..2].copy_from_slice(&[0x11, 0xFF]);
    m[2..2 + orden.len()].copy_from_slice(orden);
    m
}

fn abrir(api: &HidApi, m: &Modelo, pagina: u16) -> Option<hidapi::HidDevice> {
    api.device_list().filter(|d| d.vendor_id() == LOGITECH && m.pids.contains(&d.product_id()) && d.usage_page() == pagina).find_map(|d| d.open_device(api).ok())
}

fn leer_bateria(api: &HidApi, m: &Modelo) -> Option<(u8, bool)> {
    let orden = m.bateria?;
    let d = abrir(api, m, m.paginas[0])?;
    d.write(&paquete(&orden)).ok()?;
    let mut b = [0; 64];
    for _ in 0..8 {
        let n = d.read_timeout(&mut b, 400).ok()?;
        // Entre medio pueden llegar avisos de otra cosa, como la rueda de volumen.
        if n >= 7 && b[1..4] == [0xFF, orden[0], orden[1]] {
            return Some((porcentaje(m.curva, u16::from_be_bytes([b[4], b[5]]))?, b[6] == 3));
        }
        if n == 0 || b[2] == 0xFF {
            return None;
        }
    }
    None
}

fn poner_voz(api: &HidApi, m: &Modelo, nivel: u8) -> Result<(), String> {
    let (a, b) = m.rango;
    let mut o = m.voz.to_vec();
    o.push(a + ((b - a) as u16 * nivel.min(100) as u16 / 100) as u8);
    let d = abrir(api, m, m.paginas[1]).ok_or("Windows no deja abrir los auriculares")?;
    d.write(&paquete(&o)).map(drop).map_err(|_| "Los auriculares no aceptaron el cambio".to_string())
}

fn buscar(api: &HidApi) -> Vec<Auricular> {
    let mut r = Vec::new();
    for m in MODELOS {
        if api.device_list().any(|d| d.vendor_id() == LOGITECH && m.pids.contains(&d.product_id())) {
            let bateria = leer_bateria(api, m);
            let voz = api.device_list().any(|d| m.pids.contains(&d.product_id()) && d.vendor_id() == LOGITECH && d.usage_page() == m.paginas[1]);
            r.push(Auricular { nombre: format!("Logitech {}", m.nombre), bateria, apagado: m.bateria.is_some() && bateria.is_none(), voz, a50: false });
        }
    }
    let mut vistos = Vec::new();
    for d in api.device_list().filter(|d| d.vendor_id() == ASTRO) {
        if vistos.contains(&d.product_id()) {
            continue;
        }
        vistos.push(d.product_id());
        let a50 = d.product_id() == A50;
        let n = if a50 { "ASTRO A50".into() } else { con_marca("ASTRO", d.product_string().unwrap_or("auriculares")) };
        r.push(Auricular { a50, ..Auricular::solo(n) });
    }
    r
}

/// Fabricante del chip que usan casi todos los Royal Kludge, y también otras marcas.
const SINOWEALTH: u16 = 0x258A;

fn teclados(api: &HidApi) -> Vec<String> {
    let mut vistos = Vec::new();
    let mut r: Vec<String> = Vec::new();
    for d in api.device_list().filter(|d| d.usage_page() == 1 && d.usage() == 6) {
        let id = (d.vendor_id(), d.product_id());
        let n = d.product_string().unwrap_or_default().trim();
        let bajo = n.to_lowercase();
        // Receptores y mouses también se presentan como teclado.
        if vistos.contains(&id) || ["receiver", "mouse", "headset"].iter().any(|p| bajo.contains(p)) || crate::razer::es_raton(id.0, id.1) {
            continue;
        }
        vistos.push(id);
        r.extend(match id.0 {
            0x1532 => Some(crate::razer::nombre_teclado(id.1).unwrap_or(con_marca("Razer", n))),
            LOGITECH => Some(con_marca("Logitech", n)),
            SINOWEALTH if bajo.contains("rk") || bajo.contains("kludge") => Some(con_marca("Royal Kludge", n)),
            SINOWEALTH => Some(format!("{} (posible Royal Kludge)", if n.is_empty() { "Teclado" } else { n })),
            _ if !n.is_empty() => Some(n.to_string()),
            _ => None,
        });
    }
    r
}

fn parece_teclado(n: &str) -> bool {
    let n = n.to_lowercase();
    ["keyboard", "teclado", " kb", "kludge"].iter().any(|p| n.contains(p)) || n.starts_with("rk")
}

/// Los teclados con teclas multimedia o rueda también se presentan como mouse.
fn ratones(api: &HidApi) -> Vec<(String, bool)> {
    let mut vistos = Vec::new();
    let mut r = Vec::new();
    for d in api.device_list().filter(|d| d.usage_page() == 1 && d.usage() == 2) {
        let id = (d.vendor_id(), d.product_id());
        let n = d.product_string().unwrap_or_default().trim();
        if vistos.contains(&id) || crate::razer::es_raton(id.0, id.1) || crate::razer::nombre_teclado(id.1).is_some_and(|_| id.0 == 0x1532) || parece_teclado(n) {
            continue;
        }
        vistos.push(id);
        let logitech = id.0 == LOGITECH;
        r.push((crate::marcas::mouse(id.0, n), logitech));
    }
    r
}

pub fn con_marca(marca: &str, n: &str) -> String {
    if n.to_lowercase().contains(&marca.to_lowercase()) { n.trim().into() } else { format!("{marca} {}", n.trim()) }
}

/// Palabras que delatan la marca en el nombre que muestra Windows.
const PISTAS: &[(&str, &[&str])] = &[
    ("Redragon", &["redragon"]),
    ("Razer", &["razer", "kraken", "blackshark", "barracuda", "hammerhead"]),
    ("ASTRO", &["astro a", "astro c", "mixamp"]),
    ("Logitech", &["logitech", "logi zone", "g pro x", "pro x wireless", "g733", "g535", "g533", "g435", "g335", "g522", "g432", "g431", "g433", "g633", "g635", "g933", "g935"]),
    // De juego.
    ("HyperX", &["hyperx", "cloud ii", "cloud alpha", "cloud flight", "cloud stinger"]),
    ("SteelSeries", &["steelseries", "arctis"]),
    ("Corsair", &["corsair", "hs55", "hs65", "hs70", "hs80", "virtuoso", "void elite"]),
    ("Turtle Beach", &["turtle beach"]),
    ("ROCCAT", &["roccat"]),
    ("EPOS", &["epos", "gsp 370", "gsp 670", "gsx 1000"]),
    ("ASUS", &["asus", "rog delta", "rog strix", "rog theta", "tuf gaming h"]),
    ("MSI", &["msi", "immerse gh"]),
    ("Cooler Master", &["cooler master"]),
    ("NZXT", &["nzxt"]),
    ("Alienware", &["alienware"]),
    ("Audeze", &["audeze", "maxwell"]),
    ("Fantech", &["fantech"]),
    ("Onikuma", &["onikuma"]),
    ("T-Dagger", &["t-dagger"]),
    ("Havit", &["havit"]),
    ("Marvo", &["marvo"]),
    ("Cougar", &["cougar"]),
    ("Trust", &["trust"]),
    ("Sharkoon", &["sharkoon"]),
    ("Thermaltake", &["thermaltake"]),
    ("Bloody", &["bloody"]),
    ("Mars Gaming", &["mars gaming"]),
    ("XPG", &["xpg"]),
    // De música y uso general.
    ("JBL", &["jbl"]),
    ("ViewSonic", &["viewsonic"]),
    ("Genius", &["genius"]),
    ("Noga", &["noga"]),
    ("Sony", &["sony", "wh-1000", "wf-1000", "wh-ch", "wf-c", "inzone"]),
    ("Samsung", &["samsung", "galaxy buds"]),
    ("Apple", &["airpods"]),
    ("Beats", &["beats"]),
    ("Bose", &["bose"]),
    ("Xiaomi", &["xiaomi", "redmi buds", "mi true wireless"]),
    ("Sennheiser", &["sennheiser", "momentum true", "momentum 3", "momentum 4"]),
    ("Audio-Technica", &["audio-technica", "ath-"]),
    ("AKG", &["akg"]),
    ("Philips", &["philips"]),
    ("Panasonic", &["panasonic"]),
    ("Skullcandy", &["skullcandy"]),
    ("Edifier", &["edifier", "hecate"]),
    ("Soundcore", &["soundcore", "anker"]),
    ("Marshall", &["marshall"]),
    ("Jabra", &["jabra"]),
    ("Poly", &["plantronics", "poly voyager", "poly blackwire"]),
    ("Creative", &["creative"]),
    ("Motorola", &["motorola", "moto buds"]),
    ("Huawei", &["huawei", "freebuds"]),
    ("Nothing", &["nothing ear"]),
    ("QCY", &["qcy"]),
    ("Haylou", &["haylou"]),
    ("Baseus", &["baseus"]),
    ("SoundPEATS", &["soundpeats"]),
    ("Lenovo", &["lenovo", "thinkplus"]),
    ("Klip Xtreme", &["klip xtreme"]),
    ("Kolke", &["kolke"]),
    ("Noblex", &["noblex"]),
    ("Philco", &["philco"]),
];

/// Parlantes y pantallas de esas mismas marcas.
const OTRA_COSA: &[&str] = &["flip", "charge", "boombox", "xtreme 2", "xtreme 3", "xtreme 4", "partybox", "jbl go", "clip", "soundbar", "speaker", "parlante", "monitor", "display", " tv", "webcam", "camera", "stage"];

/// Placas de sonido del equipo: ahí puede haber cualquier auricular enchufado.
const PLACAS: &[&str] = &["realtek", "high definition audio", "conexant", "nvidia", "intel", "amd", "via hd", "idt", "steam", "virtual", "voicemeeter", "cable"];

/// Marca y modelo si el nombre los delata.
fn con_pista(n: &str) -> Option<String> {
    let bajo = n.to_lowercase();
    if OTRA_COSA.iter().any(|p| bajo.contains(p)) {
        return None;
    }
    PISTAS.iter().find(|(_, p)| p.iter().any(|p| if p.ends_with([' ', '-']) || p.len() > 6 { bajo.contains(p) } else { crate::marcas::palabra(&bajo, p) })).map(|(m, _)| con_marca(m, n))
}

/// Lo que Windows presenta como auricular aunque la marca no se conozca, como los económicos.
fn sin_pista(windows: &str, n: &str) -> Option<String> {
    let (que, bajo) = (windows.to_lowercase(), n.to_lowercase());
    let auricular = ["auricular", "audífono", "headphone", "headset", "cascos"].iter().any(|p| que.starts_with(p));
    let ajeno = PLACAS.iter().chain(OTRA_COSA).any(|p| bajo.contains(p));
    if !auricular || ajeno || !windows.contains('(') || n.is_empty() {
        return None;
    }
    let chip = bajo.starts_with("usb ") || bajo.contains("pnp") || bajo.starts_with("c-media");
    Some(if chip { format!("Auriculares genéricos ({n})") } else { n.into() })
}

/// Nombre del aparato a partir del de Windows: «Auriculares (2- Astro A50 Game)» → «Astro A50».
fn limpiar(n: &str) -> &str {
    let n = n.split_once('(').map_or(n, |(_, d)| d.trim_end().trim_end_matches(')'));
    let n = match n.split_once("- ") {
        Some((a, d)) if a.chars().all(|c| c.is_ascii_digit()) => d,
        _ => n,
    };
    [" Game", " Voice", " Chat"].iter().find_map(|s| n.strip_suffix(s)).unwrap_or(n).trim()
}

/// Suma los que Windows nombra como salida de sonido y no se reconocieron por USB.
pub fn juntar(usb: &[Auricular], salidas: impl Iterator<Item = String>) -> Vec<Auricular> {
    let mut r = usb.to_vec();
    for s in salidas {
        let n = limpiar(&s);
        let Some(n) = con_pista(n).or_else(|| sin_pista(&s, n)) else { continue };
        let bajo = n.to_lowercase();
        if !r.iter().any(|a| coincide(&a.nombre.to_lowercase(), &bajo)) {
            r.push(Auricular::solo(n));
        }
    }
    r
}

/// Los dos en minúscula. El segundo es el de Windows, que puede traer más palabras.
fn coincide(nuestro: &str, windows: &str) -> bool {
    nuestro == windows || nuestro.split_once(' ').is_some_and(|(m, modelo)| windows.contains(m) && windows.contains(modelo))
}

/// ¿Este dispositivo de sonido de Windows es de ese auricular?
pub fn es_de(nombre: &str, windows: &str) -> bool {
    let n = limpiar(windows);
    match con_pista(n) {
        Some(n) => coincide(&nombre.to_lowercase(), &n.to_lowercase()),
        // El micrófono de uno genérico lleva el mismo nombre que su salida.
        None => nombre == n || nombre.strip_prefix("Auriculares genéricos (").and_then(|r| r.strip_suffix(')')) == Some(n),
    }
}

enum Orden {
    Buscar,
    Voz(String, u8),
    Salir,
}

#[derive(Default)]
pub struct Vista {
    pub lista: Vec<Auricular>,
    /// Teclados conectados, para nombrarlos en su página.
    pub teclados: Vec<String>,
    /// Mouses que no son Logitech ni Razer conocidos, y si son Logitech.
    pub ratones: Vec<(String, bool)>,
    pub error: Option<String>,
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
}

impl Control {
    pub fn iniciar(avisar: impl Fn() + Send + 'static) -> Self {
        let vista = Arc::new(Mutex::new(Vista::default()));
        let (tx, rx) = channel();
        let v = vista.clone();
        std::thread::spawn(move || trabajar(rx, v, avisar));
        Self { vista, tx }
    }

    pub fn simulado(con_aparatos: bool) -> Self {
        let mut lista = vec![Auricular { a50: true, ..Auricular::solo("ASTRO A50".into()) }];
        if con_aparatos {
            lista = vec![
                Auricular { bateria: Some((83, false)), voz: true, ..Auricular::solo("Logitech G733".into()) },
                Auricular::solo("Razer BlackShark V2".into()),
                Auricular::solo("Redragon H510 Zeus".into()),
            ];
        }
        Self { vista: Arc::new(Mutex::new(Vista { lista, teclados: vec!["Teclado de ejemplo".into()], ratones: if con_aparatos { vec![("Redragon M711".into(), false)] } else { vec![] }, error: None })), tx: channel().0 }
    }

    pub fn buscar(&self) {
        let _ = self.tx.send(Orden::Buscar);
    }

    /// Cuánto se oye la propia voz, de 0 a 100.
    pub fn voz(&self, nombre: &str, nivel: u8) {
        let _ = self.tx.send(Orden::Voz(nombre.into(), nivel));
    }
}

impl Drop for Control {
    fn drop(&mut self) {
        let _ = self.tx.send(Orden::Salir);
    }
}

fn trabajar(rx: Receiver<Orden>, vista: Arc<Mutex<Vista>>, avisar: impl Fn()) {
    let Ok(mut aparatos) = Aparatos::nuevo() else { return };
    let mut espera = Duration::ZERO;
    let mut antes = Vec::new();
    let mut leido = std::time::Instant::now();
    loop {
        let mut pedido = true;
        let mut error = None;
        match rx.recv_timeout(espera) {
            Ok(Orden::Voz(n, v)) => {
                if let Some(m) = MODELOS.iter().find(|m| n.ends_with(&format!("Logitech {}", m.nombre))) {
                    error = poner_voz(&aparatos.api, m, v).err();
                }
            }
            Ok(Orden::Buscar) => {}
            Ok(Orden::Salir) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => pedido = false,
        }
        espera = MIRAR;
        let _ = aparatos.renovar();
        let api = &aparatos.api;
        let mut hay: Vec<_> = api.device_list().map(|d| (d.vendor_id(), d.product_id(), d.usage_page(), d.usage())).collect();
        hay.sort_unstable();
        if !pedido && hay == antes && leido.elapsed() < CADA {
            continue;
        }
        antes = hay;
        leido = std::time::Instant::now();
        let nueva = Vista { lista: buscar(api), teclados: teclados(api), ratones: ratones(api), error };
        *vista.lock().unwrap() = nueva;
        avisar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn curvas() {
        let c = G633.curva;
        assert_eq!([4200, 4100, 3900, 3750, 3150, 3100].map(|v| porcentaje(c, v)), [Some(100), Some(100), Some(70), Some(40), Some(0), None]);
        assert!(MODELOS.iter().all(|m| m.curva.windows(2).all(|w| w[0].0 > w[1].0 && w[0].1 > w[1].1)));
    }

    #[test]
    fn nombres_de_windows() {
        let usb = [Auricular { a50: true, ..Auricular::solo("ASTRO A50".into()) }, Auricular::solo("Logitech G733".into())];
        let l = ["Auriculares (2- Astro A50 Game)", "Audífono (2- Astro A50 Voice)", "Altavoces (G733 Gaming Headset)", "Altavoces (Redragon H510)", "Altavoces (Realtek(R) Audio)", "Auriculares (Razer Kraken V3)"];
        let r = juntar(&usb, l.iter().map(|s| s.to_string()));
        assert_eq!(r.iter().map(|a| a.nombre.as_str()).collect::<Vec<_>>(), ["ASTRO A50", "Logitech G733", "Redragon H510", "Razer Kraken V3"]);
    }

    #[test]
    fn sonido_de_cada_uno() {
        assert!(es_de("Logitech G733", "Altavoces (G733 Gaming Headset)"));
        assert!(es_de("Razer Kraken V3", "Micrófono (Razer Kraken V3)"));
        assert!(!es_de("Razer Kraken V3", "Altavoces (G733 Gaming Headset)"));
        assert!(!es_de("Logitech G733", "Altavoces (Realtek(R) Audio)"));
    }

    #[test]
    fn otras_marcas() {
        let l = [
            "Auriculares (JBL TUNE510BT)", "Altavoces (JBL Flip 5)", "Altavoces (JBL Quantum 100)", "Altavoces (HyperX Cloud II)", "VX2718 (NVIDIA High Definition Audio)", "Auriculares (Realtek(R) Audio)",
            "Auriculares (USB PnP Sound Device)", "Altavoces (USB Audio Device)", "Auriculares (XYZ-77)", "Auriculares (Arctis 7 Game)", "ViewSonic (Intel(R) Display Audio)", "Auriculares (NOGA NG-918)",
        ];
        let r = juntar(&[], l.iter().map(|s| s.to_string()));
        let r: Vec<_> = r.iter().map(|a| a.nombre.as_str()).collect();
        assert_eq!(r, ["JBL TUNE510BT", "JBL Quantum 100", "HyperX Cloud II", "Auriculares genéricos (USB PnP Sound Device)", "XYZ-77", "SteelSeries Arctis 7", "NOGA NG-918"]);
        assert!(es_de(r[3], "Micrófono (USB PnP Sound Device)") && es_de(r[4], "Micrófono (2- XYZ-77)") && !es_de(r[4], "Micrófono (Realtek(R) Audio)"));
        assert!(es_de(r[5], "Micrófono (Arctis 7 Chat)"));
    }

    #[test]
    fn hecate() {
        let r = juntar(&[], ["Auriculares (3- HECATE G1 GAMING HEADSET)".to_string()].into_iter());
        assert_eq!(r[0].nombre, "Edifier HECATE G1 GAMING HEADSET");
        assert!(es_de(&r[0].nombre, "Micrófono (3- HECATE G1 GAMING HEADSET)"));
    }

    #[test]
    fn mensaje_de_bateria() {
        assert_eq!(paquete(&[8, 0x0A])[..5], [0x11, 0xFF, 8, 0x0A, 0]);
    }

    /// Solo lee la lista de aparatos de Windows; no le habla a ninguno.
    #[test]
    #[ignore]
    fn ver_conectados() {
        let api = HidApi::new().unwrap();
        println!("[{:#?}\n{:#?}", teclados(&api), ratones(&api));
    }
}
