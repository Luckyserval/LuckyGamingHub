//! Webcams USB mediante Media Foundation: controles UVC y vista previa. El estándar es el mismo para
//! Razer, Logitech, Redragon y las demás, así que cada una muestra los controles que informa tener.
//! Los controles funcionan aunque otro programa esté usando el video.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPKEY_Device_BusReportedDeviceDesc, DEVPROP_TYPE_STRING};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Media::DirectShow::{IAMCameraControl, IAMVideoProcAmp};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::{GUID, HSTRING, Interface, PWSTR, Result as WR};

const AUTO: i32 = 1;
const MANUAL: i32 = 2;
/// La Kiyo original: fabricante y modelo.
pub const KIYO: &str = "1532:0e03";
/// La Kiyo Pro se cuelga si recibe muchos cambios seguidos.
const KIYO_PRO: &str = "1532:0e05";
const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Grupo {
    Imagen,
    Color,
    Lente,
}

pub struct Def {
    pub clave: &'static str,
    pub nombre: &'static str,
    pub grupo: Grupo,
    lente: bool,
    id: i32,
}

const fn d(clave: &'static str, nombre: &'static str, grupo: Grupo, lente: bool, id: i32) -> Def {
    Def { clave, nombre, grupo, lente, id }
}

pub const DEFS: &[Def] = &[
    d("brillo", "Brillo", Grupo::Imagen, false, 0),
    d("contraste", "Contraste", Grupo::Imagen, false, 1),
    d("nitidez", "Nitidez", Grupo::Imagen, false, 4),
    d("gamma", "Gamma", Grupo::Imagen, false, 5),
    d("contraluz", "Compensación de contraluz", Grupo::Imagen, false, 8),
    d("saturacion", "Saturación", Grupo::Color, false, 3),
    d("tono", "Tono", Grupo::Color, false, 2),
    d("blancos", "Balance de blancos", Grupo::Color, false, 7),
    d("color", "Color", Grupo::Color, false, 6),
    d("exposicion", "Exposición", Grupo::Lente, true, 4),
    d("ganancia", "Ganancia", Grupo::Lente, false, 9),
    d("enfoque", "Enfoque", Grupo::Lente, true, 6),
    d("zoom", "Zoom", Grupo::Lente, true, 3),
    d("horizontal", "Encuadre horizontal", Grupo::Lente, true, 0),
    d("vertical", "Encuadre vertical", Grupo::Lente, true, 1),
    d("rotacion", "Rotación", Grupo::Lente, true, 2),
    d("iris", "Iris", Grupo::Lente, true, 5),
    d("parpadeo", "Frecuencia eléctrica", Grupo::Lente, false, 13),
    d("prioridad", "Bajar los fps con poca luz", Grupo::Lente, true, 19),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Prop {
    pub def: usize,
    pub min: i32,
    pub max: i32,
    pub paso: i32,
    pub defecto: i32,
    pub admite_auto: bool,
    pub admite_manual: bool,
    pub valor: i32,
    pub auto: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Formato {
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
}

pub type Perfil = HashMap<String, (i32, bool)>;

/// Una cámara enchufada.
#[derive(Clone, Debug, PartialEq)]
pub struct Dato {
    /// Dirección que le da Windows: distingue dos del mismo modelo.
    pub enlace: String,
    pub modelo: String,
    pub nombre: String,
}

impl Dato {
    /// Solo cuentan las que están por USB: las virtuales no tienen controles.
    fn de(enlace: &str, nombre: &str) -> Option<Self> {
        let enlace = enlace.to_lowercase();
        let hex = |marca: &str| enlace.split_once(marca)?.1.get(..4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()));
        let (vid, pid) = (hex("vid_")?, hex("pid_")?);
        let bajo = nombre.to_lowercase();
        let nombre = match vid {
            "1532" if !bajo.contains("razer") => format!("Razer {nombre}"),
            "046d" if !bajo.contains("logi") => format!("Logitech {nombre}"),
            _ => nombre.to_string(),
        };
        Some(Self { modelo: format!("{vid}:{pid}"), nombre: nombre.trim().to_string(), enlace })
    }

    /// Sin una elegida, van antes las de estas marcas que la integrada de un notebook.
    fn orden(&self) -> u8 {
        match self.nombre.to_lowercase() {
            _ if self.modelo.starts_with("1532") => 0,
            _ if self.modelo.starts_with("046d") => 1,
            n if n.contains("redragon") => 2,
            _ => 3,
        }
    }
}

/// Numera las que se llaman igual, para poder distinguirlas.
fn numerar(l: &mut [Dato]) {
    let nombres: Vec<String> = l.iter().map(|d| d.nombre.clone()).collect();
    for (i, d) in l.iter_mut().enumerate() {
        let antes = nombres[..i].iter().filter(|n| **n == d.nombre).count();
        if antes > 0 {
            d.nombre = format!("{} ({})", d.nombre, antes + 1);
        }
    }
}

/// La que se quiere si está; si no, la primera de una marca conocida.
fn cual(l: &[Dato], quiero: Option<&str>) -> Option<usize> {
    l.iter().position(|d| Some(d.enlace.as_str()) == quiero).or_else(|| (0..l.len()).min_by_key(|i| l[*i].orden()))
}

/// Formato para empezar: el mayor hasta 1080p. En 4K la vista previa pesa demasiado.
pub fn formato_inicial(f: &[Formato]) -> Option<Formato> {
    f.iter().find(|f| f.ancho * f.alto <= 1920 * 1080).or(f.first()).copied()
}

pub enum Orden {
    /// Pasar a otra cámara, por su enlace.
    Elegir(String),
    Poner(usize, i32, bool),
    Aplicar(Perfil),
    Defecto,
    Ver(Formato),
    Parar,
}

pub struct Cuadro {
    pub ancho: usize,
    pub alto: usize,
    pub px: Vec<eframe::egui::Color32>,
}

#[derive(Default)]
pub struct Vista {
    pub conectada: bool,
    /// Todas las enchufadas, y la que se está manejando.
    pub camaras: Vec<Dato>,
    pub actual: Option<Dato>,
    pub props: Vec<Prop>,
    pub formatos: Vec<Formato>,
    pub viendo: bool,
    pub error: Option<String>,
    pub cuadro: Option<Cuadro>,
    pub fps: f32,
    pub pendientes: usize,
}

struct Camara {
    dato: Dato,
    fuente: IMFMediaSource,
    lector: IMFSourceReader,
    amp: Option<IAMVideoProcAmp>,
    lente: Option<IAMCameraControl>,
}

impl Drop for Camara {
    fn drop(&mut self) {
        unsafe {
            let _ = self.fuente.Shutdown();
        }
    }
}

unsafe fn texto(a: &IMFActivate, clave: &GUID) -> String {
    unsafe {
        let (mut p, mut n) = (PWSTR::null(), 0);
        if a.GetAllocatedString(clave, &mut p, &mut n).is_err() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// `\\?\usb#vid_…#7&…#{…}\global` → `usb\vid_…\7&…`
fn instancia(enlace: &str) -> Option<String> {
    let mut p = enlace.trim_start_matches(r"\\?\").split('#');
    Some(format!(r"{}\{}\{}", p.next()?, p.next()?, p.next()?))
}

/// Nombre que trae grabado la propia cámara. El de Media Foundation suele ser «Dispositivo de vídeo USB».
fn nombre_propio(enlace: &str) -> Option<String> {
    let leer = |nodo| unsafe {
        let (mut tipo, mut b) = (Default::default(), [0u16; 128]);
        let mut n = size_of_val(&b) as u32;
        let r = CM_Get_DevNode_PropertyW(nodo, &DEVPKEY_Device_BusReportedDeviceDesc, &mut tipo, Some(b.as_mut_ptr() as _), &mut n, 0);
        let t = String::from_utf16_lossy(&b[..(n as usize / 2).min(b.len())]);
        let t = t.trim_matches(['\0', ' ']).to_string();
        (r == CR_SUCCESS && tipo == DEVPROP_TYPE_STRING && !t.is_empty()).then_some(t)
    };
    let id = HSTRING::from(instancia(enlace)?);
    let (mut nodo, mut padre) = (0, 0);
    unsafe {
        if CM_Locate_DevNodeW(&mut nodo, &id, CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS {
            return None;
        }
        // El aparato completo suele decir el modelo; la interfaz de video, a veces.
        let del_padre = (CM_Get_Parent(&mut padre, nodo, 0) == CR_SUCCESS && enlace.to_lowercase().contains("&mi_")).then(|| leer(padre)).flatten();
        del_padre.or_else(|| leer(nodo))
    }
}

fn buscar() -> WR<(Vec<IMFActivate>, Vec<Dato>)> {
    unsafe {
        let mut at = None;
        MFCreateAttributes(&mut at, 1)?;
        let at = at.expect("atributos");
        at.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut lista, mut n) = (std::ptr::null_mut(), 0u32);
        MFEnumDeviceSources(&at, &mut lista, &mut n)?;
        let mut halladas = Vec::new();
        for i in 0..n as usize {
            // `read` toma la referencia, así se liberan todas al salir.
            if let Some(a) = std::ptr::read(lista.add(i)) {
                let enlace = texto(&a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK);
                if let Some(d) = Dato::de(&enlace, &nombre_propio(&enlace).unwrap_or_else(|| texto(&a, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME))) {
                    halladas.push((a, d));
                }
            }
        }
        CoTaskMemFree(Some(lista as _));
        // Windows no garantiza el orden: así el número de las repetidas no baila.
        halladas.sort_by(|a, b| a.1.enlace.cmp(&b.1.enlace));
        let (fuentes, mut datos): (Vec<_>, Vec<_>) = halladas.into_iter().unzip();
        numerar(&mut datos);
        Ok((fuentes, datos))
    }
}

impl Camara {
    fn abrir(a: &IMFActivate, dato: &Dato) -> WR<Self> {
        unsafe {
            let fuente: IMFMediaSource = a.ActivateObject()?;
            let mut at = None;
            MFCreateAttributes(&mut at, 1)?;
            let at = at.expect("atributos");
            // Deja que Windows decodifique MJPEG y convierta a RGB.
            at.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            let lector = MFCreateSourceReaderFromMediaSource(&fuente, &at)?;
            Ok(Self { dato: dato.clone(), amp: fuente.cast().ok(), lente: fuente.cast().ok(), fuente, lector })
        }
    }

    /// Vuelve a abrir la misma: es la única forma de cortar el video.
    fn reabrir(dato: &Dato) -> WR<Option<Self>> {
        let (fuentes, datos) = buscar()?;
        datos.iter().position(|d| d.enlace == dato.enlace).map(|i| Self::abrir(&fuentes[i], &datos[i])).transpose()
    }

    fn leer(&self, def: usize) -> Option<Prop> {
        let k = &DEFS[def];
        let (mut min, mut max, mut paso, mut defecto, mut caps) = (0, 0, 0, 0, 0);
        let (mut valor, mut modo) = (0, 0);
        unsafe {
            if k.lente {
                let c = self.lente.as_ref()?;
                c.GetRange(k.id, &mut min, &mut max, &mut paso, &mut defecto, &mut caps).ok()?;
                c.Get(k.id, &mut valor, &mut modo).ok()?;
            } else {
                let c = self.amp.as_ref()?;
                c.GetRange(k.id, &mut min, &mut max, &mut paso, &mut defecto, &mut caps).ok()?;
                c.Get(k.id, &mut valor, &mut modo).ok()?;
            }
        }
        (max > min).then_some(Prop {
            def,
            min,
            max,
            paso: paso.max(1),
            defecto,
            admite_auto: caps & AUTO != 0,
            admite_manual: caps & MANUAL != 0,
            valor,
            auto: modo & AUTO != 0,
        })
    }

    fn poner(&self, p: &Prop, valor: i32, auto: bool) -> WR<()> {
        let k = &DEFS[p.def];
        let auto = auto && p.admite_auto;
        let modo = if auto { AUTO } else { MANUAL };
        let valor = valor.clamp(p.min, p.max);
        let valor = p.min + (valor - p.min) / p.paso * p.paso;
        let r = unsafe {
            match (k.lente, &self.lente, &self.amp) {
                (true, Some(c), _) => c.Set(k.id, valor, modo),
                (false, _, Some(c)) => c.Set(k.id, valor, modo),
                _ => Ok(()),
            }
        };
        if self.dato.modelo == KIYO_PRO {
            std::thread::sleep(Duration::from_millis(50));
        }
        r
    }

    fn tipos(&self) -> Vec<(Formato, GUID, IMFMediaType)> {
        let mut r = Vec::new();
        for i in 0.. {
            let Ok(t) = (unsafe { self.lector.GetNativeMediaType(VIDEO, i) }) else { break };
            let dato = unsafe { (t.GetUINT64(&MF_MT_FRAME_SIZE), t.GetUINT64(&MF_MT_FRAME_RATE), t.GetGUID(&MF_MT_SUBTYPE)) };
            if let (Ok(tam), Ok(vel), Ok(sub)) = dato {
                let fps = ((vel >> 32) as f64 / (vel as u32).max(1) as f64).round() as u32;
                r.push((Formato { ancho: (tam >> 32) as u32, alto: tam as u32, fps }, sub, t));
            }
        }
        r
    }

    fn empezar(&self, f: Formato) -> WR<()> {
        unsafe {
            let tipos = self.tipos();
            // Entre los iguales se prefiere MJPEG: a 1080p es el único que sostiene los fps por USB 2.
            let elegido = tipos
                .iter()
                .filter(|t| t.0 == f)
                .min_by_key(|t| match t.1 {
                    s if s == MFVideoFormat_MJPG => 0,
                    s if s == MFVideoFormat_H264 || s == MFVideoFormat_HEVC => 2,
                    _ => 1,
                })
                .or(tipos.first())
                .ok_or(windows::core::Error::from(MF_E_INVALIDMEDIATYPE))?;
            self.lector.SetCurrentMediaType(VIDEO, None, &elegido.2)?;
            let sal = MFCreateMediaType()?;
            sal.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            sal.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            self.lector.SetCurrentMediaType(VIDEO, None, &sal)?;
            Ok(())
        }
    }

    fn cuadro(&self) -> WR<Option<Cuadro>> {
        unsafe {
            let (mut marcas, mut muestra) = (0u32, None);
            self.lector.ReadSample(VIDEO, 0, None, Some(&mut marcas), None, Some(&mut muestra))?;
            if marcas & (MF_SOURCE_READERF_ERROR.0 | MF_SOURCE_READERF_ENDOFSTREAM.0) as u32 != 0 {
                return Err(MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED.into());
            }
            let Some(m) = muestra else { return Ok(None) };
            let tam = self.lector.GetCurrentMediaType(VIDEO)?.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let (ancho, alto) = ((tam >> 32) as usize, tam as u32 as usize);
            let bufer = m.GetBufferByIndex(0)?;
            let mut px = Vec::with_capacity(ancho * alto);
            let mut copiar = |inicio: *const u8, paso: isize| {
                for y in 0..alto as isize {
                    let fila = std::slice::from_raw_parts(inicio.offset(y * paso), ancho * 4);
                    px.extend(fila.as_chunks::<4>().0.iter().map(|c| eframe::egui::Color32::from_rgb(c[2], c[1], c[0])));
                }
            };
            if let Ok(b2) = bufer.cast::<IMF2DBuffer>() {
                let (mut p, mut paso) = (std::ptr::null_mut(), 0);
                b2.Lock2D(&mut p, &mut paso)?;
                copiar(p, paso as isize);
                b2.Unlock2D()?;
            } else {
                let (mut p, mut n) = (std::ptr::null_mut(), 0);
                bufer.Lock(&mut p, None, Some(&mut n))?;
                if n as usize >= ancho * alto * 4 {
                    copiar(p, ancho as isize * 4);
                }
                bufer.Unlock()?;
            }
            Ok((px.len() == ancho * alto && !px.is_empty()).then_some(Cuadro { ancho, alto, px }))
        }
    }

    fn props(&self) -> Vec<Prop> {
        (0..DEFS.len()).filter_map(|i| self.leer(i)).collect()
    }

    fn formatos(&self) -> Vec<Formato> {
        let mut f: Vec<Formato> = Vec::new();
        for (x, ..) in self.tipos() {
            if !f.contains(&x) {
                f.push(x);
            }
        }
        f.sort_by_key(|f| std::cmp::Reverse((f.ancho * f.alto, f.fps)));
        f
    }

    fn aplicar(&self, perfil: &Perfil) -> WR<()> {
        let mut r = Ok(());
        for p in self.props() {
            if let Some((v, auto)) = perfil.get(DEFS[p.def].clave) {
                let uno = self.poner(&p, *v, *auto);
                if r.is_ok() {
                    r = uno;
                }
            }
        }
        r
    }
}

fn preparar() -> WR<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        MFStartup(MF_VERSION, MFSTARTUP_LITE)
    }
}

pub fn perfil_de(props: &[Prop]) -> Perfil {
    props.iter().map(|p| (DEFS[p.def].clave.to_string(), (p.valor, p.auto))).collect()
}

/// Para el arranque de Windows: aplica el perfil de cada cámara sin abrir ventana.
pub fn aplicar_y_salir(mut perfiles: BTreeMap<String, Perfil>) -> Result<(), String> {
    if perfiles.is_empty() {
        return Ok(());
    }
    preparar().map_err(|e| e.message())?;
    // Al iniciar sesión, la cámara puede tardar unos segundos en aparecer.
    for _ in 0..15 {
        if let Ok((fuentes, datos)) = buscar() {
            let mut listos = HashSet::new();
            for (a, d) in fuentes.iter().zip(&datos) {
                if let (Some(p), Ok(c)) = (perfiles.get(&d.modelo), Camara::abrir(a, d)) {
                    let _ = c.aplicar(p);
                    listos.insert(d.modelo.clone());
                }
            }
            perfiles.retain(|m, _| !listos.contains(m));
        }
        if perfiles.is_empty() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err("No se encontraron todas las cámaras".into())
}

pub fn diagnostico() -> Result<(), String> {
    let e = |e: windows::core::Error| format!("{e}");
    preparar().map_err(e)?;
    let (fuentes, datos) = buscar().map_err(e)?;
    if datos.is_empty() {
        return Err("no se encontró ninguna cámara USB".into());
    }
    for (a, d) in fuentes.iter().zip(&datos) {
        println!("{} ({})", d.nombre, d.modelo);
        match Camara::abrir(a, d) {
            Ok(c) => describir(&c),
            Err(x) => println!("  error: {x}"),
        }
    }
    Ok(())
}

fn describir(c: &Camara) {
    for p in c.props() {
        println!(
            "  {:<28} {:>5} [{}..{} paso {}] defecto {} {}{}{}",
            DEFS[p.def].nombre, p.valor, p.min, p.max, p.paso, p.defecto,
            if p.auto { "(en auto) " } else { "" },
            if p.admite_auto { "auto " } else { "" },
            if p.admite_manual { "manual" } else { "" },
        );
    }
    for (f, sub, _) in c.tipos() {
        let cc = String::from_utf8_lossy(&sub.data1.to_le_bytes()).into_owned();
        println!("  {}x{} a {} fps {cc}", f.ancho, f.alto, f.fps);
    }
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
}

impl Control {
    /// Dos cámaras inventadas, para revisar la página.
    pub fn simulado() -> Self {
        let mut camaras: Vec<Dato> = [("046d&pid_0893", "Logitech StreamCam"), ("1532&pid_0e05", "Razer Kiyo Pro"), ("0c45&pid_6366", "REDRAGON Live Camera")]
            .iter()
            .filter_map(|(v, n)| Dato::de(&format!("usb#vid_{v}#1"), n))
            .collect();
        numerar(&mut camaras);
        let p = |def, min, max, valor, admite_auto| Prop { def, min, max, paso: 1, defecto: valor, admite_auto, admite_manual: true, valor, auto: admite_auto };
        let props = vec![p(0, 0, 255, 128, false), p(1, 0, 255, 128, false), p(2, 0, 255, 128, false), p(5, 0, 255, 140, false), p(7, 2000, 7500, 4600, true), p(9, -11, -2, -6, true), p(11, 0, 255, 30, true), p(12, 100, 400, 100, false)];
        let formatos = [(3840, 2160, 30), (1920, 1080, 60), (1920, 1080, 30), (1280, 720, 60)].map(|(ancho, alto, fps)| Formato { ancho, alto, fps }).to_vec();
        let vista = Vista { conectada: true, actual: Some(camaras[0].clone()), camaras, props, formatos, ..Default::default() };
        Self { vista: Arc::new(Mutex::new(vista)), tx: channel().0 }
    }

    /// `perfiles` se aplican al encontrar cada modelo; `quiero` es la cámara elegida la última vez.
    pub fn iniciar(perfiles: BTreeMap<String, Perfil>, quiero: Option<String>, avisar: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let vista = Arc::new(Mutex::new(Vista::default()));
        let v = vista.clone();
        std::thread::Builder::new()
            .name("camara".into())
            .spawn(move || {
                if let Err(e) = preparar() {
                    v.lock().unwrap().error = Some(e.message());
                    return;
                }
                hilo(v, rx, perfiles, quiero, avisar);
            })
            .expect("no se pudo crear el hilo de la cámara");
        Self { vista, tx }
    }

    pub fn enviar(&self, vista: &mut Vista, o: Orden) {
        vista.pendientes += 1;
        let _ = self.tx.send(o);
    }
}

fn hilo(vista: Arc<Mutex<Vista>>, rx: Receiver<Orden>, perfiles: BTreeMap<String, Perfil>, mut quiero: Option<String>, avisar: impl Fn()) {
    let mut cam: Option<Camara> = None;
    // Las que ya recibieron su perfil: volver a elegir una no pisa lo que se movió a mano.
    let mut puestas: HashSet<String> = HashSet::new();
    let mut relistar = Instant::now();
    let mut viendo: Option<Formato> = None;
    let mut proximo = Instant::now();
    let (mut desde, mut cuenta) = (Instant::now(), 0u32);
    loop {
        let mut cola = Vec::new();
        if viendo.is_none() {
            match rx.recv_timeout(proximo.saturating_duration_since(Instant::now())) {
                Ok(o) => cola.push(o),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        loop {
            match rx.try_recv() {
                Ok(o) => cola.push(o),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let atendidas = cola.len();
        // Va antes de abrir: así se puede salir de una cámara que falla.
        if let Some(o) = cola.iter().rposition(|o| matches!(o, Orden::Elegir(_))) {
            if let Some(Orden::Elegir(e)) = cola.drain(..=o).next_back() {
                quiero = Some(e);
            }
            cam = None;
            viendo = None;
            let mut v = vista.lock().unwrap();
            v.props.clear();
            v.formatos.clear();
            v.error = None;
        }
        let r = (|| -> WR<()> {
            // Sin video, cada tanto se mira si se enchufó otra.
            if cam.is_none() || viendo.is_none() && Instant::now() >= relistar {
                relistar = Instant::now() + Duration::from_secs(6);
                let (fuentes, datos) = buscar()?;
                puestas.retain(|p| datos.iter().any(|d| d.enlace == *p));
                let i = cual(&datos, quiero.as_deref());
                {
                    let mut v = vista.lock().unwrap();
                    v.actual = i.map(|i| datos[i].clone());
                    v.camaras = datos.clone();
                }
                for (j, (a, d)) in fuentes.iter().zip(&datos).enumerate() {
                    if Some(j) != i
                        && !puestas.contains(&d.enlace)
                        && let Some(p) = perfiles.get(&d.modelo)
                        && let Ok(c) = Camara::abrir(a, d)
                    {
                        let _ = c.aplicar(p);
                        puestas.insert(d.enlace.clone());
                    }
                }
                let igual = cam.as_ref().map(|c| &c.dato.enlace) == i.map(|i| &datos[i].enlace);
                if !igual || cam.is_none() {
                    cam = None;
                    if let Some(i) = i {
                        let c = Camara::abrir(&fuentes[i], &datos[i])?;
                        if puestas.insert(c.dato.enlace.clone())
                            && let Some(p) = perfiles.get(&c.dato.modelo)
                        {
                            let _ = c.aplicar(p);
                        }
                        cam = Some(c);
                    }
                    let mut v = vista.lock().unwrap();
                    v.conectada = cam.is_some();
                    v.props.clear();
                    v.formatos = cam.as_ref().map(|c| c.formatos()).unwrap_or_default();
                    proximo = Instant::now();
                }
            }
            let mut ultimo: HashMap<usize, (i32, bool)> = HashMap::new();
            for o in cola {
                match o {
                    Orden::Elegir(_) => {}
                    Orden::Poner(d, v, a) => {
                        ultimo.insert(d, (v, a));
                    }
                    Orden::Aplicar(p) => {
                        ultimo.clear();
                        if let Some(c) = &cam {
                            let _ = c.aplicar(&p);
                        }
                        proximo = Instant::now();
                    }
                    Orden::Defecto => {
                        ultimo.clear();
                        if let Some(c) = &cam {
                            for p in c.props() {
                                let _ = c.poner(&p, p.defecto, p.admite_auto);
                            }
                        }
                        proximo = Instant::now();
                    }
                    Orden::Ver(f) => {
                        // Cambiar de formato en marcha exige volver a abrir la fuente.
                        if viendo.take().is_some()
                            && let Some(d) = cam.take().map(|c| c.dato.clone())
                        {
                            cam = Camara::reabrir(&d)?;
                        }
                        if let Some(c) = &cam {
                            c.empezar(f)?;
                            viendo = Some(f);
                            (desde, cuenta) = (Instant::now(), 0);
                        }
                    }
                    Orden::Parar => {
                        if viendo.take().is_some()
                            && let Some(d) = cam.take().map(|c| c.dato.clone())
                        {
                            cam = Camara::reabrir(&d)?;
                        }
                    }
                }
            }
            let Some(c) = &cam else { return Ok(()) };
            if !ultimo.is_empty() {
                let props = vista.lock().unwrap().props.clone();
                for (d, (v, a)) in ultimo {
                    if let Some(p) = props.iter().find(|p| p.def == d) {
                        let _ = c.poner(p, v, a); // si lo rechaza, la relectura muestra el valor real
                    }
                }
                // Al pasar a manual, la cámara informa el valor con el que se queda.
                proximo = Instant::now() + Duration::from_millis(300);
            }
            if viendo.is_some()
                && let Some(q) = c.cuadro()?
            {
                cuenta += 1;
                let mut v = vista.lock().unwrap();
                let t = desde.elapsed().as_secs_f32();
                if t >= 1.0 {
                    v.fps = cuenta as f32 / t;
                    (desde, cuenta) = (Instant::now(), 0);
                }
                v.cuadro = Some(q);
            }
            Ok(())
        })();
        let error = r.err().map(|e| {
            if let Some(c) = cam.take() {
                puestas.remove(&c.dato.enlace);
            }
            viendo = None;
            proximo = Instant::now() + Duration::from_secs(2);
            match e.code() {
                MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED => "Se perdió la conexión con la cámara".into(),
                MF_E_HW_MFT_FAILED_START_STREAMING | MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED => {
                    "Otro programa está usando el video de la cámara".to_string()
                }
                E_ACCESSDENIED => "Windows no deja usar la cámara. Actívala en Configuración > Privacidad y seguridad > Cámara, en «Permitir que las aplicaciones de escritorio accedan a la cámara»".into(),
                _ => e.message(),
            }
        });
        let sondear = Instant::now() >= proximo;
        // Con la cámara quieta, comprobar si sigue enchufada evita mostrar datos viejos.
        let props = match (&cam, sondear) {
            (Some(c), true) => Some(c.props()),
            _ => None,
        };
        if sondear {
            proximo = Instant::now() + Duration::from_secs(2);
        }
        // Una cámara puede no tener controles y dar video igual: solo se la suelta si ya no está.
        if viendo.is_none()
            && props.as_ref().is_some_and(|p| p.is_empty())
            && let Some(c) = &cam
            && !buscar().is_ok_and(|(_, l)| l.iter().any(|d| d.enlace == c.dato.enlace))
        {
            puestas.remove(&c.dato.enlace);
            cam = None;
        }
        {
            let mut v = vista.lock().unwrap();
            v.pendientes = v.pendientes.saturating_sub(atendidas);
            v.conectada = cam.is_some();
            v.viendo = viendo.is_some();
            if let Some(p) = props
                && v.pendientes == 0
            {
                v.props = p;
                v.error = None;
            }
            if error.is_some() {
                v.error = error;
            }
            if viendo.is_none() {
                v.cuadro = None;
            }
        }
        avisar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn d(vid: &str, n: &str) -> Dato {
        Dato::de(&format!(r"\\?\USB#VID_{vid}&MI_00#7&2F162BDF&0&0000#{{e5323777}}\GLOBAL"), n).unwrap()
    }

    #[test]
    fn reconoce_marcas_y_modelos() {
        let k = d("1532&PID_0E03", "Razer Kiyo");
        assert_eq!((k.modelo.as_str(), k.nombre.as_str()), (KIYO, "Razer Kiyo"));
        assert_eq!(d("1532&PID_0E05", "Kiyo Pro").modelo, KIYO_PRO);
        assert_eq!(d("046D&PID_082D", "HD Pro Webcam C920").nombre, "Logitech HD Pro Webcam C920");
        assert_eq!(d("046D&PID_0825", "Logi C270 HD WebCam").nombre, "Logi C270 HD WebCam");
        assert_eq!(instancia(r"\\?\usb#vid_1532&pid_0e03&mi_00#7&2f&0&0000#{e5}\global").as_deref(), Some(r"usb\vid_1532&pid_0e03&mi_00\7&2f&0&0000"));
        // Las virtuales y las direcciones rotas no entran.
        for e in ["", r"\\?\swd#vcamdevapi#abc", "usb#vid_15", "usb#vid_1532&pid_zzzz", "usb#vid_ñññ&pid_0e03"] {
            assert_eq!(Dato::de(e, "x"), None, "{e}");
        }
    }

    #[test]
    fn elige_y_numera() {
        let mut l = vec![d("0BDA&PID_1111", "Integrated Camera"), d("0C45&PID_6366", "REDRAGON Live Camera"), d("046D&PID_082D", "C920"), d("046D&PID_082D", "C920")];
        l[3].enlace.push('2');
        numerar(&mut l);
        assert_eq!((l[2].nombre.as_str(), l[3].nombre.as_str()), ("Logitech C920", "Logitech C920 (2)"));
        assert_eq!(cual(&l, None), Some(2));
        assert_eq!(cual(&l[..2], None), Some(1));
        let quiero = l[0].enlace.clone();
        assert_eq!(cual(&l, Some(&quiero)), Some(0));
        assert_eq!(cual(&l, Some("ya no está")), Some(2));
        assert_eq!(cual(&[], Some(&quiero)), None);
    }

    #[test]
    fn empieza_en_1080p() {
        let f = |ancho, alto, fps| Formato { ancho, alto, fps };
        assert_eq!(formato_inicial(&[f(3840, 2160, 30), f(1920, 1080, 60), f(1920, 1080, 30)]), Some(f(1920, 1080, 60)));
        assert_eq!(formato_inicial(&[f(3840, 2160, 30)]), Some(f(3840, 2160, 30)));
        assert_eq!(formato_inicial(&[]), None);
    }
}

/// Necesitan la cámara: `cargo test -- --ignored --nocapture --test-threads=1`
#[cfg(test)]
mod con_hardware {
    use super::*;

    fn abrir() -> Camara {
        let (f, d) = buscar().unwrap();
        let i = cual(&d, None).expect("sin cámara");
        Camara::abrir(&f[i], &d[i]).unwrap()
    }

    /// El hilo entero: encuentra, elige, deja ver y sobrevive a una elegida que no está.
    #[test]
    #[ignore]
    fn hilo_completo() {
        let c = Control::iniciar(BTreeMap::new(), Some("no está".into()), || {});
        let esperar = |q: &str, f: &dyn Fn(&Vista) -> bool| {
            let t = Instant::now();
            while !f(&c.vista.lock().unwrap()) {
                assert!(t.elapsed().as_secs() < 12, "{q}: {:?}", c.vista.lock().unwrap().error);
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("{q}: {} ms", t.elapsed().as_millis());
        };
        let mandar = |o| c.enviar(&mut c.vista.lock().unwrap(), o);
        esperar("lista", &|v| v.conectada && !v.props.is_empty() && !v.formatos.is_empty());
        let (d, f, n) = { let v = c.vista.lock().unwrap(); (v.actual.clone().unwrap(), formato_inicial(&v.formatos).unwrap(), v.props.len()) };
        mandar(Orden::Elegir(d.enlace.clone()));
        esperar("elegida", &|v| v.pendientes == 0 && v.props.len() == n && v.actual.as_ref() == Some(&d));
        mandar(Orden::Ver(f));
        esperar("video", &|v| v.viendo && v.cuadro.as_ref().is_some_and(|q| q.ancho == f.ancho as usize));
        // Elegir con el video andando lo corta y deja los controles.
        mandar(Orden::Elegir(d.enlace.clone()));
        esperar("otra vez", &|v| v.pendientes == 0 && !v.viendo && v.cuadro.is_none() && v.props.len() == n);
        mandar(Orden::Ver(f));
        esperar("video de nuevo", &|v| v.viendo && v.cuadro.is_some());
        mandar(Orden::Parar);
        esperar("parada", &|v| v.pendientes == 0 && !v.viendo && v.conectada);
        let t = Instant::now();
        buscar().unwrap();
        println!("buscar: {} ms", t.elapsed().as_millis());
    }

    #[test]
    #[ignore]
    fn cambia_y_restaura_el_brillo() {
        preparar().unwrap();
        let c = abrir();
        let p = c.leer(0).unwrap();
        let otro = if p.valor < p.max { p.valor + 1 } else { p.valor - 1 };
        c.poner(&p, otro, false).unwrap();
        let leido = c.leer(0).unwrap().valor;
        c.poner(&p, p.valor, p.auto).unwrap();
        assert_eq!((leido, c.leer(0).unwrap().valor), (otro, p.valor));
    }

    #[test]
    #[ignore]
    fn entrega_video_en_cada_formato_principal() {
        let _ = preparar();
        for (ancho, alto, fps) in [(1920, 1080, 30), (1280, 720, 60)] {
            let c = abrir();
            c.empezar(Formato { ancho, alto, fps }).unwrap();
            let (mut n, mut luz, mut t) = (0, 0u64, Instant::now());
            for i in 0..75 {
                if i == 15 {
                    (n, t) = (0, Instant::now());
                }
                if let Some(q) = c.cuadro().unwrap() {
                    assert_eq!((q.ancho, q.alto), (ancho as usize, alto as usize));
                    luz = q.px.iter().step_by(97).map(|p| p.g() as u64).sum::<u64>() / (q.px.len() as u64 / 97);
                    n += 1;
                }
            }
            println!("{ancho}x{alto}: {:.1} fps, luz media {luz}/255", n as f32 / t.elapsed().as_secs_f32());
            assert!(n > 0);
        }
    }
}
