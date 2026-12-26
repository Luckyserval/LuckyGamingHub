//! Mouse Logitech por HID++ 2.0, sin programas de Logitech ni OpenLogi. Pensado para el
//! G309 LIGHTSPEED. Las funciones y sus formatos se tomaron de OpenLogi (Apache-2.0,
//! https://github.com/AprilNEA/OpenLogi) y se reescribieron para esta app.
//!
//! Lo que se escribe es temporal: dura hasta que el mouse se apaga. Nunca se toca la memoria
//! interna de perfiles; por eso la app vuelve a aplicar lo elegido al reconectarse.

use crate::acciones::{self, Accion};
use crate::aparatos::Aparatos;
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LOGITECH: u16 = 0x046D;
/// Marca nuestras preguntas, para no confundir las respuestas con las de otro programa.
const YO: u8 = 0x0C;
const ESPERA: Duration = Duration::from_millis(1500);
const CADA: Duration = Duration::from_secs(60);
const REINTENTO: Duration = Duration::from_secs(10);

const RAIZ: u8 = 0;
const NOMBRE: u16 = 0x0005;
const CONEXION: u16 = 0x1D4B;
const BATERIA: u16 = 0x1004;
const DPI: u16 = 0x2202;
const FRECUENCIA: u16 = 0x8061;
const PERFILES: u16 = 0x8100;
const BOTONES: u16 = 0x8110;

/// Posición del botón de DPI en el G309. Las anteriores: izquierdo, derecho, rueda, atrás y adelante.
pub const BOTON_DPI: u8 = 5;
/// Los que se pueden reasignar. Los clics izquierdo y derecho nunca se tocan.
pub const REASIGNABLES: [(u8, &str); 4] = [(2, "Clic de la rueda"), (3, "Lateral trasero"), (4, "Lateral delantero"), (BOTON_DPI, "Botón de DPI")];
pub const DPI_RAPIDOS: [u16; 6] = [400, 800, 1200, 1600, 2400, 3200];

const DEL_MOUSE: u8 = 1;
const DE_LA_APP: u8 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Estado {
    pub nombre: String,
    /// `None` mientras el mouse carga sin haber medido todavía.
    pub porcentaje: Option<u8>,
    pub cargando: bool,
    pub dpi: u16,
    pub dpis: Vec<u16>,
    pub hz: u16,
    pub hzs: Vec<u16>,
    /// El mouse obedece a la app y no a su perfil interno.
    pub de_la_app: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Falla {
    Buscando,
    NoHay,
    /// El receptor está, pero el mouse no contesta.
    Apagado,
    Otra(String),
}

/// Lo que eligió el usuario. Vacío: manda el perfil interno del mouse.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Elegido {
    pub dpi: Option<u16>,
    pub hz: Option<u16>,
    /// Botones reasignados, por posición. Los que faltan hacen lo de siempre.
    pub botones: BTreeMap<u8, Accion>,
}

pub enum Orden {
    Aplicar(Elegido),
    PerfilDelMouse,
    /// `true`: dejar los botones como de fábrica antes de terminar.
    Salir(bool),
}

pub struct Vista {
    pub estado: Result<Estado, Falla>,
    pub error: Option<String>,
    /// Botones apretados ahora, un bit por posición. Solo se sabe si manda la app.
    pub apretados: u16,
}

type R<T> = Result<T, Falla>;

struct Mouse {
    /// Mensajes cortos: por ahí avisa el receptor que el mouse está apagado.
    corto: Option<HidDevice>,
    largo: HidDevice,
    indice: u8,
    nombre: String,
    bateria: u8,
    dpi: u8,
    frecuencia: u8,
    perfiles: u8,
    conexion: u8,
    botones: u8,
    /// Lo que envía cada botón de fábrica.
    mapa: Vec<u8>,
    /// Botones apretados, en el orden en que llegaron.
    pulsos: Vec<u16>,
    dpis: Vec<u16>,
    hzs: Vec<u16>,
    /// Llegó un aviso espontáneo mientras se esperaba otra cosa.
    aviso: Option<Aviso>,
}

#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
enum Aviso {
    Cambio,
    Reconexion,
}

/// ¿El mensaje contesta a `pedido` (índice, función del mouse, función y marca)?
fn respuesta(m: &[u8], pedido: [u8; 3]) -> Option<R<[u8; 16]>> {
    let [i, f, q] = pedido;
    if m.len() < 7 || m[1] != i {
        return None;
    }
    if m[2..4] == [f, q] {
        let mut d = [0; 16];
        let n = (m.len() - 4).min(16);
        d[..n].copy_from_slice(&m[4..4 + n]);
        return Some(Ok(d));
    }
    if m[3..5] != [f, q] {
        return None;
    }
    match m[2] {
        // Error del receptor (HID++ 1.0): el mouse no está al alcance.
        0x8F => Some(Err(Falla::Apagado)),
        0xFF => Some(Err(Falla::Otra(match m[5] {
            2 | 3 => "El mouse no admite ese valor".into(),
            8 => "El mouse está ocupado".into(),
            5 | 9 => "El mouse no lo permite en este modo".into(),
            e => format!("El mouse rechazó el pedido (código {e})"),
        }))),
        _ => None,
    }
}

impl Mouse {
    fn llamar(&mut self, funcion: u8, n: u8, args: &[u8]) -> R<[u8; 16]> {
        let pedido = [self.indice, funcion, n << 4 | YO];
        let mut m = [0u8; 20];
        m[0] = 0x11;
        m[1..4].copy_from_slice(&pedido);
        m[4..4 + args.len()].copy_from_slice(args);
        self.largo.write(&m).map_err(|_| Falla::NoHay)?;
        let limite = Instant::now() + ESPERA;
        while Instant::now() < limite {
            for m in self.recibir(20)? {
                if let Some(r) = respuesta(&m, pedido) {
                    return r;
                }
                self.anotar(&m);
            }
        }
        Err(Falla::Apagado)
    }

    fn recibir(&self, ms: i32) -> R<Vec<Vec<u8>>> {
        let mut r = Vec::new();
        for (d, ms) in [(Some(&self.largo), ms), (self.corto.as_ref(), 0)] {
            let Some(d) = d else { continue };
            let mut b = [0u8; 32];
            let n = d.read_timeout(&mut b, ms).map_err(|_| Falla::NoHay)?;
            if n > 0 {
                r.push(b[..n].to_vec());
            }
        }
        Ok(r)
    }

    fn anotar(&mut self, m: &[u8]) {
        if m.len() < 5 || m[1] != self.indice {
            return;
        }
        if m[2] == self.botones && self.botones != 0 && m[3] == 0 && m.len() > 5 {
            self.pulsos.push(u16::from_be_bytes([m[4], m[5]]));
            return;
        }
        // Los avisos espontáneos llevan marca 0; el resto son respuestas a otros programas.
        let a = if m[2] == 0x41 && m[0] == 0x10 {
            // Aviso del receptor: el bit 6 indica que se perdió el enlace.
            if m[4] & 0x40 == 0 { Aviso::Reconexion } else { Aviso::Cambio }
        } else if m[3] & 0x0F != 0 {
            return;
        } else if m[2] == self.conexion && self.conexion != 0 {
            Aviso::Reconexion
        } else if [self.bateria, self.dpi, self.frecuencia, self.perfiles].contains(&m[2]) {
            Aviso::Cambio
        } else {
            return;
        };
        if self.aviso.is_none_or(|b| a > b) {
            self.aviso = Some(a);
        }
    }

    /// Posición de una función en este mouse; 0 si no la tiene.
    fn funcion(&mut self, id: u16) -> R<u8> {
        Ok(self.llamar(RAIZ, 0, &id.to_be_bytes())?[0])
    }

    fn abrir() -> R<Self> {
        Self::abrir_en(&HidApi::new().map_err(|e| Falla::Otra(e.to_string()))?)
    }

    fn abrir_en(api: &HidApi) -> R<Self> {
        let mut peor = Falla::NoHay;
        for l in api.device_list().filter(|d| d.vendor_id() == LOGITECH && d.usage_page() == 0xFF00 && d.usage() == 2) {
            // 1: mouse por receptor. 0xFF: conectado directo.
            for indice in [1, 0xFF] {
                let Ok(largo) = l.open_device(api) else { continue };
                let corto = api
                    .device_list()
                    .find(|d| (d.product_id(), d.interface_number(), d.serial_number()) == (l.product_id(), l.interface_number(), l.serial_number()) && d.usage_page() == 0xFF00 && d.usage() == 1)
                    .and_then(|d| d.open_device(api).ok());
                let m = Mouse { corto, largo, indice, nombre: String::new(), bateria: 0, dpi: 0, frecuencia: 0, perfiles: 0, conexion: 0, botones: 0, mapa: vec![], pulsos: vec![], dpis: vec![], hzs: vec![], aviso: None };
                match m.preparar() {
                    Ok(Some(m)) => return Ok(m),
                    Ok(None) => {}
                    Err(e) if indice == 1 => peor = e,
                    Err(_) => {}
                }
            }
        }
        Err(peor)
    }

    /// `None` si no es un mouse con las funciones que se usan aquí.
    fn preparar(mut self) -> R<Option<Self>> {
        let n = self.funcion(NOMBRE)?;
        self.dpi = self.funcion(DPI)?;
        self.frecuencia = self.funcion(FRECUENCIA)?;
        self.bateria = self.funcion(BATERIA)?;
        self.perfiles = self.funcion(PERFILES)?;
        self.conexion = self.funcion(CONEXION)?;
        self.botones = self.funcion(BOTONES)?;
        if [n, self.botones, self.dpi, self.frecuencia, self.bateria, self.perfiles].contains(&0) {
            return Ok(None);
        }
        // Tipo 3: mouse.
        if self.llamar(n, 2, &[])?[0] != 3 {
            return Ok(None);
        }
        let largo = self.llamar(n, 0, &[])?[0].min(48);
        let mut nombre = Vec::new();
        while nombre.len() < largo as usize {
            nombre.extend(self.llamar(n, 1, &[nombre.len() as u8])?);
        }
        nombre.truncate(largo as usize);
        self.nombre = String::from_utf8_lossy(&nombre).trim_end_matches('\0').to_string();

        let cuantos = self.llamar(self.botones, 0, &[])?[0].min(16) as usize;
        // De fábrica el G309 los numera en orden (leído el 2026-12-25). No se usa lo que tenga
        // ahora: podría ser un botón que la app dejó silenciado.
        self.mapa = (1..=cuantos as u8).collect();

        let mut palabras = Vec::new();
        for pagina in 0..16 {
            palabras.extend_from_slice(&self.llamar(self.dpi, 2, &[0, 0, pagina])?[3..]);
            if let Some(l) = lista_dpi(&palabras) {
                self.dpis = l;
                break;
            }
        }
        let bits = self.llamar(self.frecuencia, 1, &[])?[1];
        self.hzs = (0..7).filter(|i| bits & 1 << i != 0).map(|i| 125 << i).collect();
        if self.dpis.is_empty() || self.hzs.is_empty() {
            return Err(Falla::Otra("El mouse describió sus valores de una forma desconocida".into()));
        }
        Ok(Some(self))
    }

    fn leer_dpi(&mut self) -> R<([u8; 16], u16)> {
        let p = self.llamar(self.dpi, 5, &[0])?;
        Ok((p, u16::from_be_bytes([p[1], p[2]])))
    }

    fn leer_hz(&mut self) -> R<u16> {
        // El enlace inalámbrico y el directo guardan valores aparte.
        let enlace = (self.indice != 0xFF) as u8;
        match self.llamar(self.frecuencia, 2, &[enlace])?[0] {
            i @ 0..7 => Ok(125 << i),
            _ => Err(Falla::Otra("El mouse informó una frecuencia desconocida".into())),
        }
    }

    fn estado(&mut self) -> R<Estado> {
        let b = self.llamar(self.bateria, 1, &[])?;
        let cargando = matches!(b[2], 1 | 2 | 4);
        Ok(Estado {
            nombre: self.nombre.clone(),
            porcentaje: Some(b[0].min(100)).filter(|p| *p > 0 || !cargando),
            cargando,
            dpi: self.leer_dpi()?.1,
            dpis: self.dpis.clone(),
            hz: self.leer_hz()?,
            hzs: self.hzs.clone(),
            de_la_app: self.modo()? == DE_LA_APP,
        })
    }

    fn modo(&mut self) -> R<u8> {
        Ok(self.llamar(self.perfiles, 2, &[])?[0])
    }

    fn poner_modo(&mut self, modo: u8) -> R<()> {
        self.llamar(self.perfiles, 1, &[modo]).map(drop)
    }

    fn poner_dpi(&mut self, dpi: u16) -> R<()> {
        if !self.dpis.contains(&dpi) {
            return Err(Falla::Otra("El mouse no admite ese DPI".into()));
        }
        let puede = self.llamar(self.dpi, 1, &[0])?[2];
        let [a, b] = dpi.to_be_bytes();
        // Un solo mensaje lleva eje X, eje Y y altura de despegue: esta última se conserva.
        let [c, d] = if puede & 1 != 0 { [a, b] } else { [0, 0] };
        let altura = if puede & 2 != 0 { self.leer_dpi()?.0[9] } else { 0 };
        self.llamar(self.dpi, 6, &[0, a, b, c, d, altura])?;
        match self.leer_dpi()?.1 {
            v if v == dpi => Ok(()),
            v => Err(Falla::Otra(format!("El mouse quedó en {v} DPI"))),
        }
    }

    fn poner_hz(&mut self, hz: u16) -> R<()> {
        if !self.hzs.contains(&hz) {
            return Err(Falla::Otra("El mouse no admite esa frecuencia".into()));
        }
        self.llamar(self.frecuencia, 3, &[(hz / 125).trailing_zeros() as u8])?;
        match self.leer_hz() {
            Ok(v) if v != hz => Err(Falla::Otra(format!("El mouse quedó en {v} Hz"))),
            // El enlace puede resincronizarse justo después: el mouse ya había aceptado.
            _ => Ok(()),
        }
    }

    fn aplicar(&mut self, e: &Elegido) -> R<()> {
        if *e == Elegido::default() {
            return Ok(());
        }
        // Lo no elegido se conserva: al cambiar de modo el mouse puede volver a otros valores.
        let dpi = e.dpi.unwrap_or(self.leer_dpi()?.1);
        let hz = e.hz.unwrap_or(self.leer_hz()?);
        // Con su perfil interno al mando, el G309 rechaza los dos cambios (código 5).
        if self.modo()? != DE_LA_APP {
            self.poner_modo(DE_LA_APP)?;
        }
        if self.leer_hz()? != hz {
            self.poner_hz(hz)?;
        }
        if self.leer_dpi()?.1 != dpi {
            self.poner_dpi(dpi)?;
        }
        let mapa = mapa_con(&self.mapa, &e.botones);
        self.llamar(self.botones, 4, &mapa)?;
        self.llamar(self.botones, 1, &[]).map(drop)
    }

    #[cfg(test)]
    fn leer_mapa(&mut self) -> R<[u8; 16]> {
        self.llamar(self.botones, 3, &[])
    }

    /// Los botones vuelven a lo de fábrica, sin tocar el resto.
    fn soltar_botones(&mut self) -> R<()> {
        let mapa = self.mapa.clone();
        self.llamar(self.botones, 4, &mapa)?;
        self.llamar(self.botones, 2, &[]).map(drop)
    }

    fn perfil_del_mouse(&mut self) -> R<()> {
        // Pasar por el otro modo obliga al mouse a releer su perfil.
        self.poner_modo(DE_LA_APP)?;
        let r = self.soltar_botones();
        // Aunque falle lo anterior, el perfil interno tiene que recuperar el mando.
        self.poner_modo(DEL_MOUSE).and(r)
    }

    fn ciclar_dpi(&mut self) -> R<()> {
        let v = siguiente_dpi(self.leer_dpi()?.1);
        self.poner_dpi(v)
    }
}

fn siguiente_dpi(v: u16) -> u16 {
    DPI_RAPIDOS.into_iter().find(|d| *d > v).unwrap_or(DPI_RAPIDOS[0])
}

/// Qué envía cada botón: 0 lo silencia, y entonces actúa la app.
fn mapa_con(fabrica: &[u8], botones: &BTreeMap<u8, Accion>) -> Vec<u8> {
    let mut m = fabrica.to_vec();
    for (i, v) in m.iter_mut().enumerate().skip(2) {
        *v = match botones.get(&(i as u8)) {
            None if i as u8 == BOTON_DPI => 0,
            None => *v,
            Some(Accion::Clic(n)) => *n,
            Some(_) => 0,
        };
    }
    m
}

/// Teclas que dejó apretadas cada botón. Al descartarse las suelta, para que ninguna quede trabada.
#[derive(Default)]
struct Teclado(BTreeMap<u8, Vec<u16>>);

impl Teclado {
    fn soltar(&mut self, boton: u8) {
        if let Some(t) = self.0.remove(&boton) {
            acciones::teclas(&t, false);
        }
    }

    fn soltar_todo(&mut self) {
        while let Some((_, t)) = self.0.pop_first() {
            acciones::teclas(&t, false);
        }
    }
}

impl Drop for Teclado {
    fn drop(&mut self) {
        self.soltar_todo();
    }
}

/// Valores y rangos (`desde, 0xE000 | paso, hasta`) terminados en cero. `None` si falta el final.
fn lista_dpi(bytes: &[u8]) -> Option<Vec<u16>> {
    let palabras: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
    let fin = palabras.iter().position(|p| *p == 0)?;
    let mut r: Vec<u16> = Vec::new();
    let mut i = 0;
    while i < fin {
        let p = palabras[i];
        if p >= 0xE000 {
            let (paso, desde, hasta) = (p & 0x1FFF, *r.last()?, palabras[i + 1]);
            if paso == 0 || hasta <= desde || hasta >= 0xE000 {
                return Some(vec![]);
            }
            r.extend((desde..=hasta).step_by(paso as usize).skip(1));
            if r.last() != Some(&hasta) {
                r.push(hasta);
            }
            i += 2;
        } else {
            r.push(p);
            i += 1;
        }
    }
    Some(r)
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
    hilo: Option<std::thread::JoinHandle<()>>,
}

impl Control {
    pub fn iniciar(elegido: Elegido, avisar: impl Fn() + Send + 'static) -> Self {
        let vista = Arc::new(Mutex::new(Vista { estado: Err(Falla::Buscando), error: None, apretados: 0 }));
        let (tx, rx) = channel();
        let v = vista.clone();
        let hilo = Some(std::thread::spawn(move || trabajar(elegido, rx, v, avisar)));
        Self { vista, tx, hilo }
    }

    pub fn simulado(hay: bool) -> Self {
        let dpis = (100..=12_800).step_by(50).chain((12_900..=25_600).step_by(100)).collect();
        let estado = Estado { nombre: "G309 LIGHTSPEED".into(), porcentaje: Some(45), cargando: false, dpi: 800, dpis, hz: 1000, hzs: vec![125, 250, 500, 1000], de_la_app: false };
        Self { vista: Arc::new(Mutex::new(Vista { estado: if hay { Ok(estado) } else { Err(Falla::NoHay) }, error: None, apretados: 0 })), tx: channel().0, hilo: None }
    }

    pub fn enviar(&self, o: Orden) {
        let _ = self.tx.send(o);
    }

    /// Termina y espera, para que el mouse quede como corresponde.
    pub fn cerrar(&mut self, soltar_botones: bool) {
        self.enviar(Orden::Salir(soltar_botones));
        if let Some(h) = self.hilo.take() {
            let limite = Instant::now() + Duration::from_secs(3);
            while !h.is_finished() && Instant::now() < limite {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

/// Aplica lo elegido una vez y termina, para el inicio de Windows.
pub fn aplicar_una_vez(e: &Elegido) -> Result<(), String> {
    Mouse::abrir()
        .and_then(|mut m| {
            m.aplicar(e)?;
            // Nadie queda para atender los botones silenciados.
            m.soltar_botones()
        })
        .map_err(|f| format!("{f:?}"))
}

fn trabajar(mut elegido: Elegido, rx: Receiver<Orden>, vista: Arc<Mutex<Vista>>, avisar: impl Fn()) {
    let mut mouse: Option<Mouse> = None;
    let mut aparatos: Option<Aparatos> = None;
    let mut proxima = Instant::now();
    // Aplicar lo elegido al encontrar el mouse y cada vez que vuelve.
    let mut reaplicar = true;
    let mut teclado = Teclado::default();
    let mut apretados = 0u16;
    loop {
        let orden = if mouse.is_some() {
            // Con el mouse abierto, la espera la hace la lectura de avisos.
            rx.try_recv().map_err(|e| matches!(e, std::sync::mpsc::TryRecvError::Disconnected))
        } else {
            rx.recv_timeout(proxima.saturating_duration_since(Instant::now())).map_err(|e| e == RecvTimeoutError::Disconnected)
        };
        if matches!(orden, Err(true)) {
            return;
        }
        let mut error = None;
        if let Ok(o) = orden {
            // Las teclas apretadas pertenecen a la asignación anterior.
            teclado.soltar_todo();
            let (nuevo, r) = match o {
                Orden::Salir(soltar) => {
                    if let Some(m) = mouse.as_mut().filter(|_| soltar && !elegido.botones.is_empty()) {
                        let _ = m.soltar_botones();
                    }
                    return;
                }
                Orden::Aplicar(e) => {
                    let r = mouse.as_mut().map(|m| m.aplicar(&e));
                    (e, r)
                }
                Orden::PerfilDelMouse => (Elegido::default(), mouse.as_mut().map(Mouse::perfil_del_mouse)),
            };
            elegido = nuevo;
            error = Some(match r {
                Some(Err(Falla::Otra(t))) => Some(t),
                _ => None,
            });
            proxima = Instant::now();
        }
        if let Some(m) = &mut mouse {
            match m.recibir(100) {
                Ok(l) => l.iter().for_each(|x| m.anotar(x)),
                // Se desenchufó el receptor.
                Err(_) => proxima = Instant::now(),
            }
            for ahora in std::mem::take(&mut m.pulsos) {
                for (boton, _) in REASIGNABLES {
                    let bit = 1 << boton;
                    if ahora & bit == apretados & bit {
                        continue;
                    }
                    if ahora & bit == 0 {
                        teclado.soltar(boton);
                        crate::teclas::propio(boton, None);
                        continue;
                    }
                    let accion = elegido.botones.get(&boton).or((boton == BOTON_DPI).then_some(&Accion::CicloDpi));
                    let r = match accion {
                        Some(Accion::Teclas(t)) => {
                            acciones::teclas(t, true);
                            teclado.0.insert(boton, t.clone());
                            Ok(())
                        }
                        Some(Accion::Abrir(p)) => acciones::abrir(p),
                        Some(a @ (Accion::Texto(_) | Accion::Macro(_))) => {
                            crate::teclas::propio(boton, Some(a));
                            Ok(())
                        }
                        Some(Accion::CicloDpi) => {
                            proxima = Instant::now();
                            m.ciclar_dpi().map_err(|f| format!("No se pudo cambiar el DPI: {f:?}"))
                        }
                        _ => Ok(()),
                    };
                    if let Err(t) = r {
                        error = Some(Some(t));
                    }
                }
                apretados = ahora;
                vista.lock().unwrap().apretados = ahora;
                avisar();
            }
            if let Some(a) = m.aviso.take() {
                reaplicar |= a == Aviso::Reconexion;
                proxima = Instant::now();
            }
        }
        if Instant::now() < proxima && error.is_none() {
            continue;
        }
        let r = (|| {
            if mouse.is_none() {
                let otra = |e: hidapi::HidError| Falla::Otra(e.to_string());
                match &mut aparatos {
                    Some(a) => drop(a.renovar().map_err(otra)?),
                    None => aparatos = Some(Aparatos::nuevo().map_err(otra)?),
                }
                mouse = Some(Mouse::abrir_en(&aparatos.as_ref().unwrap().api)?);
            }
            let m = mouse.as_mut().unwrap();
            if std::mem::take(&mut reaplicar)
                && let Err(e) = m.aplicar(&elegido)
            {
                match e {
                    Falla::Otra(t) => error = Some(Some(t)),
                    e => return Err(e),
                }
            }
            m.estado()
        })();
        proxima = Instant::now() + if r.is_ok() { CADA } else { REINTENTO };
        if r.is_err() {
            mouse = None;
            reaplicar = true;
            teclado.soltar_todo();
            apretados = 0;
            vista.lock().unwrap().apretados = 0;
        }
        let mut v = vista.lock().unwrap();
        let cambio = v.estado != r || error.as_ref().is_some_and(|e| *e != v.error);
        v.estado = r;
        if let Some(e) = error {
            v.error = e;
        }
        drop(v);
        if cambio {
            avisar();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dpi_del_g309() {
        let b: Vec<u8> = [100u16, 0xE032, 12_800, 0xE064, 25_600, 0].iter().flat_map(|p| p.to_be_bytes()).collect();
        let l = lista_dpi(&b).unwrap();
        assert_eq!((l.len(), l[0], l[1], l[254], l[255], *l.last().unwrap()), (383, 100, 150, 12_800, 12_900, 25_600));
        assert_eq!(lista_dpi(&b[..10]), None);
        assert_eq!(lista_dpi(&[0x03, 0x20, 0x06, 0x40, 0, 0]), Some(vec![800, 1600]));
        assert_eq!(lista_dpi(&[0x03, 0x20, 0xE0, 0x00, 0x06, 0x40, 0, 0]), Some(vec![]));
    }

    #[test]
    fn respuestas_y_errores() {
        let p = [1, 9, 0x5C];
        let mut m = [0u8; 20];
        m[..6].copy_from_slice(&[0x11, 1, 9, 0x5C, 0, 3]);
        assert_eq!(respuesta(&m, p).unwrap().unwrap()[1], 3);
        // La misma pregunta hecha por otro programa no es para nosotros.
        m[3] = 0x5A;
        assert_eq!(respuesta(&m, p), None);
        assert_eq!(respuesta(&[0x10, 1, 0x8F, 9, 0x5C, 9, 0], p), Some(Err(Falla::Apagado)));
        assert!(matches!(respuesta(&[0x10, 1, 0xFF, 9, 0x5C, 2, 0], p), Some(Err(Falla::Otra(_)))));
        assert_eq!(respuesta(&[0x10, 1, 0xFF, 9, 0x5A, 2, 0], p), None);
    }

    #[test]
    fn botones_y_dpi() {
        let fabrica = [1, 2, 3, 4, 5, 0];
        assert_eq!(mapa_con(&fabrica, &BTreeMap::new()), fabrica);
        let b = BTreeMap::from([(0, Accion::Nada), (2, Accion::Clic(4)), (4, Accion::Teclas(vec![0x70]))]);
        // Los clics principales no cambian aunque la configuración lo pida.
        assert_eq!(mapa_con(&fabrica, &b), [1, 2, 4, 4, 0, 0]);
        assert_eq!([100, 400, 850, 3200, 25_600].map(siguiente_dpi), [400, 800, 1200, 400, 400]);
    }

    #[test]
    #[ignore]
    fn leer_mouse_real() {
        let t = Instant::now();
        let mut m = Mouse::abrir().unwrap();
        let mut e = m.estado().unwrap();
        println!("{} valores de DPI, en {:?}", e.dpis.len(), t.elapsed());
        e.dpis.clear();
        println!("{e:?} capacidades {:02x?}", m.llamar(m.dpi, 1, &[0]).unwrap());
        let ahora = m.llamar(m.botones, 3, &[]).unwrap();
        println!("botones {:?}, ahora {ahora:?}", m.mapa);
    }

    /// Cambia DPI y frecuencia un instante y vuelve al perfil del mouse.
    #[test]
    #[ignore]
    fn escribir_mouse_real() {
        let mut m = Mouse::abrir().unwrap();
        let antes = m.estado().unwrap();
        assert!(!antes.de_la_app, "ya lo maneja otra app: no se toca");
        let otro_dpi = if antes.dpi == 850 { 900 } else { 850 };
        let dpi = m.aplicar(&Elegido { dpi: Some(otro_dpi), hz: None, ..Default::default() });
        let e1 = m.estado();
        let hz = m.aplicar(&Elegido { dpi: Some(otro_dpi), hz: Some(500), ..Default::default() });
        let e2 = m.estado();
        // Primero se restaura; recién después se comprueba.
        let vuelta = m.perfil_del_mouse();
        std::thread::sleep(Duration::from_millis(300));
        let fin = m.estado();
        let ver = |e: &R<Estado>| e.as_ref().map(|e| (e.dpi, e.hz, e.de_la_app)).map_err(Clone::clone);
        println!("antes {:?}\ndpi {dpi:?} {:?}\nhz {hz:?} {:?}\nvuelta {vuelta:?} {:?}", (antes.dpi, antes.hz), ver(&e1), ver(&e2), ver(&fin));
        if ver(&fin).is_ok_and(|f| f.0 != antes.dpi) {
            println!("DPI repuesto a mano: {:?}", m.poner_dpi(antes.dpi));
        }
        assert_eq!(ver(&e1), Ok((otro_dpi, antes.hz, true)));
        assert_eq!(ver(&e2), Ok((otro_dpi, 500, true)));
        assert_eq!(ver(&fin), Ok((antes.dpi, antes.hz, false)));
    }

    /// Lo mismo, por el camino que usa la ventana.
    #[test]
    #[ignore]
    fn control_mouse_real() {
        let c = Control::iniciar(Elegido::default(), || {});
        let esperar = |f: &dyn Fn(&Estado) -> bool| {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(6) {
                if c.vista.lock().unwrap().estado.as_ref().is_ok_and(f) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            false
        };
        assert!(esperar(&|e| !e.de_la_app));
        let antes = c.vista.lock().unwrap().estado.clone().unwrap();
        let t = Instant::now();
        c.enviar(Orden::Aplicar(Elegido { dpi: Some(850), hz: None, ..Default::default() }));
        let ida = esperar(&|e| e.dpi == 850 && e.de_la_app);
        println!("aplicado en {:?}", t.elapsed());
        c.enviar(Orden::PerfilDelMouse);
        let vuelta = esperar(&|e| (e.dpi, e.hz, e.de_la_app) == (antes.dpi, antes.hz, false));
        println!("ida {ida} vuelta {vuelta} error {:?}", c.vista.lock().unwrap().error);
        assert!(ida && vuelta);
    }

    /// Silencia el lateral delantero un instante y vuelve al perfil del mouse.
    #[test]
    #[ignore]
    fn botones_mouse_real() {
        let mut m = Mouse::abrir().unwrap();
        let e = Elegido { botones: BTreeMap::from([(4, Accion::Teclas(vec![0x87]))]), ..Default::default() };
        let ida = m.aplicar(&e);
        let con = m.leer_mapa();
        let vuelta = m.perfil_del_mouse();
        let sin = m.leer_mapa();
        println!("ida {ida:?} {con:?}\nvuelta {vuelta:?} {sin:?} modo {:?}", m.modo());
        assert_eq!((&con.unwrap()[..6], &sin.unwrap()[..6]), (&[1, 2, 3, 4, 0, 0][..], &m.mapa[..6]));
        assert_eq!(m.modo(), Ok(DEL_MOUSE));
    }

    #[test]
    #[ignore]
    fn volver_al_perfil_real() {
        let mut m = Mouse::abrir().unwrap();
        println!("estaba: modo {:?}, botones {:?}", m.modo(), m.leer_mapa());
        m.perfil_del_mouse().unwrap();
        let e = m.estado().unwrap();
        println!("quedó: modo {:?}, botones {:?}, {} DPI {} Hz", m.modo(), m.leer_mapa(), e.dpi, e.hz);
    }
}
