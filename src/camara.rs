//! Webcam Razer Kiyo mediante Media Foundation: controles UVC y vista previa.
//! Los controles funcionan aunque otro programa esté usando el video.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Media::DirectShow::{IAMCameraControl, IAMVideoProcAmp};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree};
use windows::core::{GUID, Interface, PWSTR, Result as WR};

const AUTO: i32 = 1;
const MANUAL: i32 = 2;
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

pub enum Orden {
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
    pub props: Vec<Prop>,
    pub formatos: Vec<Formato>,
    pub viendo: bool,
    pub error: Option<String>,
    pub cuadro: Option<Cuadro>,
    pub fps: f32,
    pub pendientes: usize,
}

struct Camara {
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

fn buscar() -> WR<Option<IMFActivate>> {
    unsafe {
        let mut at = None;
        MFCreateAttributes(&mut at, 1)?;
        let at = at.expect("atributos");
        at.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
        let (mut lista, mut n) = (std::ptr::null_mut(), 0u32);
        MFEnumDeviceSources(&at, &mut lista, &mut n)?;
        let mut hallada = None;
        for i in 0..n as usize {
            // `read` toma la referencia, así se liberan todas al salir.
            if let Some(a) = std::ptr::read(lista.add(i)) {
                let enlace = texto(&a, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK).to_lowercase();
                if enlace.contains("vid_1532&pid_0e03") {
                    hallada = Some(a);
                }
            }
        }
        CoTaskMemFree(Some(lista as _));
        Ok(hallada)
    }
}

impl Camara {
    fn abrir() -> WR<Option<Self>> {
        let Some(a) = buscar()? else { return Ok(None) };
        unsafe {
            let fuente: IMFMediaSource = a.ActivateObject()?;
            let mut at = None;
            MFCreateAttributes(&mut at, 1)?;
            let at = at.expect("atributos");
            // Deja que Windows decodifique MJPEG y convierta a RGB.
            at.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            let lector = MFCreateSourceReaderFromMediaSource(&fuente, &at)?;
            Ok(Some(Self { amp: fuente.cast().ok(), lente: fuente.cast().ok(), fuente, lector }))
        }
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
        unsafe {
            match (k.lente, &self.lente, &self.amp) {
                (true, Some(c), _) => c.Set(k.id, valor, modo),
                (false, _, Some(c)) => c.Set(k.id, valor, modo),
                _ => Ok(()),
            }
        }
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
                .min_by_key(|t| if t.1 == MFVideoFormat_MJPG { 0 } else { 1 })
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

/// Para el arranque de Windows: aplica el perfil sin abrir ventana.
pub fn aplicar_y_salir(perfil: &Perfil) -> Result<(), String> {
    preparar().map_err(|e| e.message())?;
    // Al iniciar sesión, la cámara puede tardar unos segundos en aparecer.
    for _ in 0..15 {
        if let Ok(Some(c)) = Camara::abrir() {
            return c.aplicar(perfil).map_err(|e| e.message());
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err("No se encontró la Razer Kiyo".into())
}

pub fn diagnostico() -> Result<(), String> {
    let e = |e: windows::core::Error| format!("{e}");
    preparar().map_err(e)?;
    let Some(c) = Camara::abrir().map_err(e)? else { return Err("no se encontró la Kiyo".into()) };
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
    Ok(())
}

pub struct Control {
    pub vista: Arc<Mutex<Vista>>,
    tx: Sender<Orden>,
}

impl Control {
    pub fn iniciar(perfil: Option<Perfil>, avisar: impl Fn() + Send + 'static) -> Self {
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
                hilo(v, rx, perfil, avisar);
            })
            .expect("no se pudo crear el hilo de la cámara");
        Self { vista, tx }
    }

    pub fn enviar(&self, vista: &mut Vista, o: Orden) {
        vista.pendientes += 1;
        let _ = self.tx.send(o);
    }
}

fn hilo(vista: Arc<Mutex<Vista>>, rx: Receiver<Orden>, perfil: Option<Perfil>, avisar: impl Fn()) {
    let mut cam: Option<Camara> = None;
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
        let r = (|| -> WR<()> {
            if cam.is_none() {
                cam = Camara::abrir()?;
                if let (Some(c), Some(p)) = (&cam, &perfil) {
                    let _ = c.aplicar(p);
                }
                let mut v = vista.lock().unwrap();
                v.conectada = cam.is_some();
                v.formatos = cam.as_ref().map(|c| c.formatos()).unwrap_or_default();
                proximo = Instant::now();
            }
            let mut ultimo: HashMap<usize, (i32, bool)> = HashMap::new();
            for o in cola {
                match o {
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
                        if viendo.take().is_some() {
                            cam = None;
                            cam = Camara::abrir()?;
                        }
                        if let Some(c) = &cam {
                            c.empezar(f)?;
                            viendo = Some(f);
                            (desde, cuenta) = (Instant::now(), 0);
                        }
                    }
                    Orden::Parar => {
                        if viendo.take().is_some() {
                            cam = None;
                            cam = Camara::abrir()?;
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
            cam = None;
            viendo = None;
            proximo = Instant::now() + Duration::from_secs(2);
            match e.code() {
                MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED => "Se perdió la conexión con la cámara".into(),
                MF_E_HW_MFT_FAILED_START_STREAMING | MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED => {
                    "Otro programa está usando el video de la cámara".to_string()
                }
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
        if props.as_ref().is_some_and(|p| p.is_empty()) {
            cam = None;
            viendo = None;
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

/// Necesitan la cámara: `cargo test -- --ignored --nocapture --test-threads=1`
#[cfg(test)]
mod con_hardware {
    use super::*;

    #[test]
    #[ignore]
    fn cambia_y_restaura_el_brillo() {
        preparar().unwrap();
        let c = Camara::abrir().unwrap().expect("sin Kiyo");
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
            let c = Camara::abrir().unwrap().expect("sin Kiyo");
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
