//! Protocolo HID de la base ASTRO A50 de 4.ª generación (9886:002C).
//!
//! Petición:  02 | comando | largo | datos… (64 bytes, relleno con ceros)
//! Respuesta: 02 | estado  | largo | datos…
//! OJO: hay documentación que describe una cabecera de 4 bytes con número de secuencia.
//! En esta base ese byte es el largo: mandar ahí otra cosa la cuelga y corta el audio.
//! Por eso `abrir` valida la identidad antes de nada y no se reintenta tras un silencio.
//! Todos los ajustes tienen una copia activa y otra guardada; `guardar` copia una en la otra.

use crate::aparatos::Aparatos;
use hidapi::HidDevice;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VID: u16 = 0x9886;
const PID: u16 = 0x002C;
const USAGE_PAGE: u16 = 0xFF32;

pub const GANANCIA_MAX: i32 = 7;
pub const FREC_MIN: u16 = 80;
pub const FREC_MAX: u16 = 15_000;
pub const ANCHO_MIN: f32 = 0.1;
pub const ANCHO_MAX: f32 = 3.0;
pub const NOMBRE_MAX: usize = 49;
pub const APAGADOS: [u8; 5] = [10, 15, 20, 25, 30];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Banda {
    pub ganancia: i32,
    pub frecuencia: u16,
    /// Ancho relativo a la frecuencia central. Es 0 en las bandas 1 y 5.
    pub ancho: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub nombre: String,
    pub bandas: [Banda; 5],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Nivel {
    StreamMic = 0,
    StreamChat = 1,
    StreamJuego = 2,
    StreamAux = 3,
    Mic = 4,
    Retorno = 5,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ajustes {
    pub presets: [Preset; 3],
    pub niveles: [u8; 6],
    pub puerta: u8,
    pub eq_mic: u8,
    /// 0 = solo chat, 255 = solo juego.
    pub balance: u8,
    pub avisos: u8,
    pub apagado: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estado {
    pub encendido: bool,
    pub en_base: bool,
    pub bateria: u8,
    pub cargando: bool,
    pub balance_actual: u8,
    /// 1 a 3.
    pub preset_activo: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    NoConectada,
    SinAuriculares,
    Ocupada,
    /// La base calló o contestó algo inesperado: no se le habla más hasta que la persona lo pida.
    NoResponde,
    Otro(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoConectada => write!(f, "No se encuentra la base de los A50"),
            Error::SinAuriculares => write!(f, "La base no logra hablar con los auriculares"),
            Error::Ocupada => write!(f, "Otro programa está usando la base (¿ASTRO Command Center?)"),
            Error::NoResponde => write!(
                f,
                "La base dejó de responder, así que la app dejó de hablarle. Si no hay sonido, desconéctala 30 segundos y vuelve a conectarla"
            ),
            Error::Otro(t) => write!(f, "{t}"),
        }
    }
}

type R<T> = Result<T, Error>;

fn peticion(cmd: u8, datos: &[u8]) -> [u8; 64] {
    let mut b = [0u8; 64];
    b[0] = 0x02;
    b[1] = cmd;
    b[2] = datos.len() as u8;
    b[3..3 + datos.len()].copy_from_slice(datos);
    b
}

fn respuesta(b: &[u8]) -> R<Vec<u8>> {
    if b.len() < 3 || b[0] != 0x02 || b[1] > 2 {
        return Err(Error::NoResponde);
    }
    let datos = &b[3..(3 + b[2] as usize).min(b.len())];
    match b[1] {
        0x00 | 0x02 => Ok(datos.to_vec()),
        _ => {
            let texto = datos.get(4..).unwrap_or(&[]);
            let texto: Vec<u8> = texto.iter().copied().take_while(|c| *c != 0).collect();
            let texto = String::from_utf8_lossy(&texto).into_owned();
            if texto.contains("SLAVE") {
                Err(Error::SinAuriculares)
            } else {
                Err(Error::Otro(format!("La base rechazó la orden: {texto}")))
            }
        }
    }
}

pub struct Base {
    hid: HidDevice,
}

impl Base {
    pub fn abrir(aparatos: &mut Aparatos) -> R<Self> {
        aparatos.renovar().map_err(|e| Error::Otro(e.to_string()))?;
        let api = &aparatos.api;
        let info = api
            .device_list()
            .find(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == USAGE_PAGE)
            .ok_or(Error::NoConectada)?;
        let hid = info.open_device(api).map_err(|_| Error::Ocupada)?;
        let mut base = Self { hid };
        // Única consulta sin datos (02 03 00…). Si la identidad no sale donde se espera,
        // el formato no es el que conocemos y no se manda nada más.
        let id = base.pedir(0x03, &[])?;
        if id.get(4..8) != Some(&[0x86, 0x98, 0x2C, 0x00]) {
            return Err(Error::NoResponde);
        }
        Ok(base)
    }

    fn pedir(&mut self, cmd: u8, datos: &[u8]) -> R<Vec<u8>> {
        self.pedir_con(cmd, datos, 3000)
    }

    fn pedir_con(&mut self, cmd: u8, datos: &[u8], espera_ms: i32) -> R<Vec<u8>> {
        let mut b = [0u8; 64];
        // Vacía respuestas viejas o de otro programa antes de preguntar.
        while self.hid.read_timeout(&mut b, 0).map_err(|_| Error::NoConectada)? > 0 {}
        self.hid.write(&peticion(cmd, datos)).map_err(|_| Error::NoResponde)?;
        match self.hid.read_timeout(&mut b, espera_ms) {
            Ok(0) => Err(Error::NoResponde),
            Ok(n) => respuesta(&b[..n]),
            Err(_) => Err(Error::NoConectada),
        }
    }

    fn leer(&mut self, cmd: u8, datos: &[u8], minimo: usize) -> R<Vec<u8>> {
        let r = self.pedir(cmd, datos)?;
        if r.len() < minimo {
            return Err(Error::Otro(format!("Respuesta incompleta al comando {cmd:02X}")));
        }
        Ok(r)
    }

    /// Envía un ajuste y comprueba que la base lo confirme con el eco esperado.
    fn poner(&mut self, cmd: u8, datos: &[u8], eco: &[u8]) -> R<()> {
        let r = self.pedir(cmd, datos)?;
        if r.starts_with(eco) {
            Ok(())
        } else {
            Err(Error::Otro(format!("La base no confirmó el comando {cmd:02X}")))
        }
    }

    pub fn estado(&mut self) -> R<Estado> {
        let e = self.leer(0x54, &[], 1)?[0];
        let b = self.leer(0x7C, &[], 1)?[0];
        Ok(Estado {
            en_base: e & 1 != 0,
            encendido: e & 2 != 0,
            bateria: (b & 0x7F).min(100),
            cargando: b & 0x80 != 0,
            balance_actual: self.leer(0x72, &[], 1)?[0],
            preset_activo: self.leer(0x6C, &[], 1)?[0].clamp(1, 3),
        })
    }

    /// Devuelve (activos, guardados).
    pub fn ajustes(&mut self) -> R<(Ajustes, Ajustes)> {
        let mut par = [Vec::new(), Vec::new()];
        for p in 1..=3u8 {
            let g = self.leer(0x69, &[p], 12)?;
            let mut bandas = [[Banda { ganancia: 0, frecuencia: 1000, ancho: 0.0 }; 5]; 2];
            for b in 0..5usize {
                let r = self.leer(0x70, &[p, b as u8 + 1], 11)?;
                let v = |i: usize| u16::from_le_bytes([r[3 + i * 2], r[4 + i * 2]]);
                for (c, copia) in bandas.iter_mut().enumerate() {
                    copia[b] = Banda {
                        ganancia: g[2 + c * 5 + b] as i32 - 12,
                        ancho: v(c) as f32 / 4096.0,
                        frecuencia: v(2 + c),
                    };
                }
            }
            for c in 0..2u8 {
                let n = self.leer(0x6E, &[p, c], 2)?;
                let n: Vec<u8> = n[2..].iter().copied().take_while(|x| *x != 0).collect();
                par[c as usize].push(Preset {
                    nombre: String::from_utf8_lossy(&n).into_owned(),
                    bandas: bandas[c as usize],
                });
            }
        }
        let mut niveles = [[0u8; 6]; 2];
        for i in 0..6u8 {
            let r = self.leer(0x68, &[i], 4)?;
            niveles[0][i as usize] = r[2];
            niveles[1][i as usize] = r[3];
        }
        let puerta = self.leer(0x6A, &[], 3)?;
        let mut salida = Vec::new();
        for (c, presets) in par.into_iter().enumerate() {
            let k = [c as u8];
            salida.push(Ajustes {
                presets: presets.try_into().expect("siempre son tres"),
                niveles: niveles[c],
                puerta: puerta[1 + c],
                eq_mic: self.leer(0x7B, &k, 1)?[0],
                balance: self.leer(0x77, &k, 1)?[0],
                avisos: self.leer(0x7A, &k, 1)?[0],
                apagado: self.leer(0x78, &k, 1)?[0],
            });
        }
        let guardados = salida.pop().expect("dos copias");
        Ok((salida.pop().expect("dos copias"), guardados))
    }

    pub fn firmware_base(&mut self) -> R<String> {
        let i = self.leer(0x03, &[], 25)?;
        let menor = self.leer(0x55, &[], 1)?[0];
        Ok(format!("{}.{menor}", u32::from_le_bytes([i[21], i[22], i[23], i[24]])))
    }

    pub fn firmware_auriculares(&mut self) -> R<String> {
        let m = self.leer(0xDA, &[0x0A], 4)?;
        let menor = self.leer(0xD6, &[0x0A], 1)?[0];
        Ok(format!("{}.{menor}", u32::from_le_bytes([m[0], m[1], m[2], m[3]])))
    }

    pub fn ejecutar(&mut self, o: &Orden) -> R<()> {
        match o {
            Orden::Activar(p) => self.poner(0x67, &[*p], &[0x67, *p]),
            Orden::Nivel(n, v) => {
                self.poner(0x62, &[*n as u8, (*v).min(100)], &[0x62, *n as u8])
            }
            Orden::Puerta(v) => self.poner(0x64, &[(*v).min(3)], &[(*v).min(3)]),
            Orden::EqMic(v) => self.poner(0x71, &[(*v).min(2)], &[0x71]),
            Orden::Balance(v) => self.poner(0x73, &[*v], &[0x73]),
            Orden::Avisos(v) => self.poner(0x76, &[(*v).min(100)], &[0x76]),
            Orden::Apagado(v) => self.poner(0x74, &[*v], &[0x74]),
            Orden::Ganancias(p, g) => {
                let mut d = [*p, 0, 0, 0, 0, 0];
                for (x, g) in d[1..].iter_mut().zip(g) {
                    *x = (g.clamp(&-GANANCIA_MAX, &GANANCIA_MAX) + 12) as u8;
                }
                self.poner(0x63, &d, &[0x63, *p])
            }
            Orden::Banda(p, n, b) => {
                let ancho = if matches!(n, 1 | 5) {
                    0
                } else {
                    (b.ancho.clamp(ANCHO_MIN, ANCHO_MAX) * 4096.0).round() as u16
                };
                let (a, f) = (ancho.to_le_bytes(), b.frecuencia.clamp(FREC_MIN, FREC_MAX).to_le_bytes());
                self.poner(0x6F, &[*p, *n, a[0], a[1], f[0], f[1]], &[0x6F, *p, *n])
            }
            Orden::Nombre(p, n) => {
                let n = recortar(n);
                let mut d = vec![*p, n.len() as u8 + 1];
                d.extend_from_slice(n.as_bytes());
                d.push(0);
                self.poner(0x6D, &d, &[0x6D, *p])
            }
            Orden::Guardar => {
                // Tarda unos 2 s; el código 2 significa "ocupada, reintentar".
                for _ in 0..3 {
                    let r = self.pedir_con(0x61, &[], 4000)?;
                    match r.get(1) {
                        Some(0) => return Ok(()),
                        Some(2) => std::thread::sleep(Duration::from_millis(1500)),
                        _ => break,
                    }
                }
                Err(Error::Otro("La base no pudo guardar los ajustes".into()))
            }
            Orden::Releer => Ok(()),
        }
    }
}

/// Recorta a lo que admite la base sin partir una letra con tilde.
pub fn recortar(n: &str) -> &str {
    let mut fin = n.len().min(NOMBRE_MAX);
    while !n.is_char_boundary(fin) {
        fin -= 1;
    }
    &n[..fin]
}

#[derive(Clone, Debug, PartialEq)]
pub enum Orden {
    Activar(u8),
    Nivel(Nivel, u8),
    Puerta(u8),
    EqMic(u8),
    Balance(u8),
    Avisos(u8),
    Apagado(u8),
    Ganancias(u8, [i32; 5]),
    Banda(u8, u8, Banda),
    Nombre(u8, String),
    Guardar,
    Releer,
}

impl Orden {
    /// Dos órdenes con la misma clave tocan lo mismo: solo importa la última.
    fn clave(&self) -> (u8, u8, u8) {
        match self {
            Orden::Activar(_) => (0, 0, 0),
            Orden::Nivel(n, _) => (1, *n as u8, 0),
            Orden::Puerta(_) => (2, 0, 0),
            Orden::EqMic(_) => (3, 0, 0),
            Orden::Balance(_) => (4, 0, 0),
            Orden::Avisos(_) => (5, 0, 0),
            Orden::Apagado(_) => (6, 0, 0),
            Orden::Ganancias(p, _) => (8, *p, 0),
            Orden::Banda(p, n, _) => (9, *p, *n),
            Orden::Nombre(p, _) => (10, *p, 0),
            Orden::Guardar => (11, 0, 0),
            Orden::Releer => (12, 0, 0),
        }
    }
}

/// Deja solo la última orden de cada clave, en el orden en que quedaron.
fn compactar(cola: Vec<Orden>) -> Vec<Orden> {
    let mut r: Vec<Orden> = Vec::with_capacity(cola.len());
    for o in cola {
        // "Guardar" es una barrera: lo anterior debe escribirse antes.
        let desde = r.iter().rposition(|x| *x == Orden::Guardar).map_or(0, |i| i + 1);
        if let Some(i) = r[desde..].iter().position(|x| x.clave() == o.clave()) {
            r.remove(desde + i);
        }
        r.push(o);
    }
    r
}

/// Órdenes necesarias para pasar de unos ajustes a otros.
pub fn diferencias(de: &Ajustes, a: &Ajustes) -> Vec<Orden> {
    let mut r = Vec::new();
    for (i, (x, y)) in de.presets.iter().zip(&a.presets).enumerate() {
        let p = i as u8 + 1;
        if x.nombre != y.nombre {
            r.push(Orden::Nombre(p, y.nombre.clone()));
        }
        let g = |q: &Preset| q.bandas.map(|b| b.ganancia);
        if g(x) != g(y) {
            r.push(Orden::Ganancias(p, g(y)));
        }
        for (n, (b, c)) in x.bandas.iter().zip(&y.bandas).enumerate() {
            if (b.frecuencia, b.ancho) != (c.frecuencia, c.ancho) {
                r.push(Orden::Banda(p, n as u8 + 1, *c));
            }
        }
    }
    use Nivel::*;
    for n in [StreamMic, StreamChat, StreamJuego, StreamAux, Mic, Retorno] {
        if de.niveles[n as usize] != a.niveles[n as usize] {
            r.push(Orden::Nivel(n, a.niveles[n as usize]));
        }
    }
    let mut si = |cambia: bool, o: Orden| cambia.then(|| r.push(o));
    si(de.puerta != a.puerta, Orden::Puerta(a.puerta));
    si(de.eq_mic != a.eq_mic, Orden::EqMic(a.eq_mic));
    si(de.balance != a.balance, Orden::Balance(a.balance));
    si(de.avisos != a.avisos, Orden::Avisos(a.avisos));
    si(de.apagado != a.apagado, Orden::Apagado(a.apagado));
    r
}

/// Lo que ve la interfaz. El hilo de trabajo nunca retiene el candado mientras habla por USB.
#[derive(Default)]
pub struct Vista {
    pub conectada: bool,
    pub error: Option<Error>,
    pub estado: Estado,
    pub ajustes: Option<Ajustes>,
    pub guardados: Option<Ajustes>,
    pub fw_base: String,
    pub fw_auriculares: String,
    pub pendientes: usize,
    pub guardando: bool,
    /// La persona pidió conectar. Sin esto no se envía ni un byte.
    pub activa: bool,
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
}

impl Control {
    pub fn iniciar(avisar: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let vista = Arc::new(Mutex::new(Vista::default()));
        let v = vista.clone();
        std::thread::Builder::new()
            .name("a50".into())
            .spawn(move || hilo(v, rx, avisar))
            .expect("no se pudo crear el hilo de los A50");
        Self { vista, tx }
    }

    /// Datos inventados y ninguna comunicación USB, para revisar la interfaz.
    pub fn simulado(avisar: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel::<Orden>();
        let plano = |n: &str| crate::eq::fabrica().into_iter().find(|p| p.nombre == n).expect("existe");
        let ajustes = Ajustes {
            presets: [plano("ASTRO"), plano("MEDIA"), plano("STUDIO")],
            niveles: [80, 60, 100, 50, 75, 20],
            puerta: 2,
            eq_mic: 0,
            balance: 128,
            avisos: 40,
            apagado: 15,
        };
        let vista = Arc::new(Mutex::new(Vista {
            conectada: true,
            activa: true,
            estado: Estado { encendido: true, en_base: false, bateria: 72, cargando: false, balance_actual: 150, preset_activo: 1 },
            guardados: Some(ajustes.clone()),
            ajustes: Some(ajustes),
            fw_base: "40372.43".into(),
            fw_auriculares: "39964.43".into(),
            ..Default::default()
        }));
        let v = vista.clone();
        std::thread::spawn(move || {
            for o in rx {
                let mut v = v.lock().unwrap();
                v.pendientes -= 1;
                if o == Orden::Guardar {
                    v.guardados = v.ajustes.clone();
                    v.guardando = false;
                }
                avisar();
            }
        });
        Self { vista, tx }
    }

    pub fn conectar(&self) {
        let mut v = self.vista.lock().unwrap();
        v.activa = true;
        v.error = None;
        self.enviar(&mut v, Orden::Releer);
    }

    /// Hay que llamarla con la vista ya bloqueada, para que el contador cuadre.
    pub fn enviar(&self, vista: &mut Vista, o: Orden) {
        vista.pendientes += 1;
        vista.guardando |= o == Orden::Guardar;
        let _ = self.tx.send(o);
    }
}

const SONDEO: Duration = Duration::from_secs(3);

fn hilo(vista: Arc<Mutex<Vista>>, rx: Receiver<Orden>, avisar: impl Fn()) {
    let mut aparatos = match Aparatos::nuevo() {
        Ok(a) => a,
        Err(e) => {
            vista.lock().unwrap().error = Some(Error::Otro(e.to_string()));
            return;
        }
    };
    let mut base: Option<Base> = None;
    let mut proximo = Instant::now();
    let mut releer = true;
    loop {
        let mut cola = Vec::new();
        match rx.recv_timeout(proximo.saturating_duration_since(Instant::now())) {
            Ok(o) => {
                cola.push(o);
                cola.extend(rx.try_iter());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let atendidas = cola.len();
        if !vista.lock().unwrap().activa {
            vista.lock().unwrap().pendientes = 0;
            proximo = Instant::now() + Duration::from_secs(3600);
            continue;
        }
        let habia_guardar = cola.contains(&Orden::Guardar);
        let r = (|| -> R<()> {
            if base.is_none() {
                base = Some(Base::abrir(&mut aparatos)?);
                releer = true;
            }
            let b = base.as_mut().expect("recién abierta");
            let mut fallo = None;
            for o in compactar(cola) {
                releer |= matches!(o, Orden::Guardar | Orden::Releer);
                if let Err(e) = b.ejecutar(&o) {
                    // La interfaz ya muestra el valor nuevo: hay que volver al real.
                    releer = true;
                    if matches!(e, Error::NoConectada | Error::NoResponde) {
                        return Err(e);
                    }
                    fallo = Some(e);
                }
            }
            if Instant::now() >= proximo || releer {
                let estado = b.estado()?;
                let mut v = vista.lock().unwrap();
                if v.pendientes <= atendidas {
                    // Al apagar o encender los auriculares puede cambiar la copia activa.
                    releer |= v.estado.encendido != estado.encendido;
                    v.estado = estado;
                }
                proximo = Instant::now() + SONDEO;
            }
            if releer {
                let (a, g) = b.ajustes()?;
                let fb = b.firmware_base()?;
                // Solo se pregunta a los auriculares si están encendidos y falta el dato.
                let (encendido, falta) = {
                    let v = vista.lock().unwrap();
                    (v.estado.encendido, v.fw_auriculares.is_empty())
                };
                let fa = match (encendido && falta).then(|| b.firmware_auriculares()) {
                    Some(Err(Error::NoResponde)) => return Err(Error::NoResponde),
                    Some(Ok(f)) => f,
                    _ => String::new(),
                };
                let mut v = vista.lock().unwrap();
                if v.pendientes <= atendidas {
                    v.ajustes = Some(a);
                    releer = false;
                }
                v.guardados = Some(g);
                v.fw_base = fb;
                if !fa.is_empty() {
                    v.fw_auriculares = fa;
                }
            }
            fallo.map_or(Ok(()), Err)
        })();
        {
            let mut v = vista.lock().unwrap();
            v.pendientes = v.pendientes.saturating_sub(atendidas);
            if habia_guardar {
                v.guardando = false;
            }
            match r {
                Ok(()) => {
                    v.conectada = true;
                    // Un error de orden queda a la vista hasta el siguiente sondeo limpio.
                    v.error = None;
                }
                Err(e) => {
                    if matches!(e, Error::NoConectada | Error::Ocupada | Error::NoResponde) {
                        base = None;
                        v.activa &= e != Error::NoResponde;
                        v.conectada = false;
                        v.ajustes = None;
                        v.guardados = None;
                    }
                    v.error = Some(e);
                    proximo = Instant::now() + SONDEO;
                }
            }
        }
        avisar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_de_peticiones() {
        assert_eq!(&peticion(0x62, &[5, 40])[..6], &[2, 0x62, 2, 5, 40, 0]);
        // Sin datos, el largo tiene que ser 0: otro valor cuelga la base.
        assert_eq!(&peticion(0x54, &[])[..4], &[2, 0x54, 0, 0]);
        assert_eq!(&peticion(0xDA, &[0x0A])[..5], &[2, 0xDA, 1, 0x0A, 0]);
    }

    #[test]
    fn formato_de_respuestas() {
        assert_eq!(respuesta(&[2, 2, 2, 7, 8, 9]).unwrap(), vec![7, 8]);
        // Un largo mayor que lo recibido no debe provocar un fallo.
        assert_eq!(respuesta(&[2, 2, 60, 7]).unwrap(), vec![7]);
        let mut e = vec![2, 1, 30, 1, 0, 0, 0];
        e.extend_from_slice(b"HID_ERROR_SLAVE_TIMEOUT\0");
        assert_eq!(respuesta(&e), Err(Error::SinAuriculares));
    }

    #[test]
    fn firmware_como_lo_da_command_center() {
        // La base real dio 157 al leer con un byte de más: 40372 = B4 9D 00 00.
        assert_eq!(u32::from_le_bytes([0xB4, 0x9D, 0, 0]), 40372);
        assert_eq!(u32::from_le_bytes([0x9D, 0, 0, 0]), 157);
    }

    #[test]
    fn compacta_pero_respeta_guardar() {
        let r = compactar(vec![
            Orden::Balance(1), Orden::Balance(2), Orden::Guardar, Orden::Balance(3), Orden::Balance(4),
        ]);
        assert_eq!(r, vec![Orden::Balance(2), Orden::Guardar, Orden::Balance(4)]);
    }

    #[test]
    fn recorta_sin_partir_letras() {
        let n = "ñ".repeat(40);
        assert_eq!(recortar(&n).len(), 48);
    }
}
