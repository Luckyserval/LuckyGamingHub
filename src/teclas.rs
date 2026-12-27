//! Teclas reasignadas, macros y mapa de calor, para cualquier teclado.
//!
//! Se hace con un gancho de teclado de Windows: no se escribe nada en el teclado. Del uso se
//! guarda solo cuántas veces se apretó cada tecla, nunca el orden ni lo que se escribe.

use crate::acciones::{self, Accion};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Tecla física: código de barrido, con este bit si es «extendida». No depende del idioma.
pub type Tecla = u16;
pub const EXT: Tecla = 0x100;
/// Ctrl fantasma que Windows inventa junto con AltGr.
const CTRL_DE_ALTGR: u32 = 0x21D;
const ALTGR: Tecla = EXT | 0x38;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Repetir {
    #[default]
    UnaVez,
    Mantener,
    Alternar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Paso {
    /// Código de tecla de Windows.
    pub tecla: u16,
    pub abajo: bool,
    /// Milisegundos de espera antes de este paso.
    pub espera: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    pub nombre: String,
    pub pasos: Vec<Paso>,
    pub repetir: Repetir,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    pub teclas: BTreeMap<Tecla, Accion>,
    /// Botones de cualquier mouse: 3 rueda, 4 atrás, 5 adelante.
    pub raton: BTreeMap<u8, Accion>,
    pub macros: Vec<Macro>,
    /// Contar pulsaciones para el mapa de calor.
    pub calor: bool,
    pub solo_ventana: bool,
}

impl Ajustes {
    fn asigna(&self) -> bool {
        !self.teclas.is_empty() || !self.raton.is_empty()
    }

    pub fn en_fondo(&self) -> bool {
        !self.solo_ventana && (self.asigna() || self.calor)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Calor {
    /// Segundos desde 1970 del primer conteo.
    pub desde: u64,
    pub teclas: BTreeMap<Tecla, u64>,
}

fn ruta() -> PathBuf {
    crate::config::carpeta().join("calor.json")
}

impl Calor {
    fn leer() -> Self {
        std::fs::read(ruta()).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    fn guardar(&self) {
        let tmp = ruta().with_extension("json.tmp");
        if let Ok(t) = serde_json::to_vec(self)
            && std::fs::write(&tmp, t).is_ok()
        {
            let _ = std::fs::rename(&tmp, ruta());
        }
    }
}

/// Qué está esperando la interfaz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Captura {
    /// La próxima tecla física, para elegirla.
    Tecla,
    /// Una combinación, para asignarla.
    Combinacion,
    Macro,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Capturado {
    Tecla(Tecla),
    Combinacion(Vec<u16>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Origen {
    Tecla(Tecla),
    Boton(u8),
    /// Botón que el G309 le avisa a la app.
    Propio(u8),
}

enum Tarea {
    Abajo(Origen, Accion),
    Repite(Origen),
    Arriba(Origen),
    SoltarTodo,
    Salir,
}

#[derive(Default)]
struct Estado {
    ajustes: Ajustes,
    pausado: bool,
    captura: Option<Captura>,
    capturado: Option<Capturado>,
    /// Modificadores apretados durante una captura de combinación.
    juntas: Vec<u16>,
    grabado: Vec<Paso>,
    ultimo: Option<Instant>,
    /// Teclas apretadas y último aviso de cada una.
    abajo: HashMap<Tecla, Instant>,
    /// Lo que se retiene mientras siguen apretadas, aunque la asignación cambie en el medio.
    retenidas: HashMap<Origen, ()>,
    calor: Calor,
    calor_nuevo: bool,
}

struct Motor {
    estado: Mutex<Estado>,
    tareas: Mutex<Option<Sender<Tarea>>>,
    /// Hilo del gancho; 0 si no corre.
    hilo: AtomicU32,
    raton: AtomicBool,
    /// La página de teclado está a la vista: cada tecla se muestra al momento.
    mirando: AtomicBool,
    avisar: Mutex<Option<Box<dyn Fn() + Send>>>,
}

static MOTOR: OnceLock<Motor> = OnceLock::new();

fn motor() -> &'static Motor {
    MOTOR.get_or_init(|| Motor { estado: Default::default(), tareas: Mutex::new(None), hilo: AtomicU32::new(0), raton: AtomicBool::new(false), mirando: AtomicBool::new(false), avisar: Mutex::new(None) })
}

fn mandar(t: Tarea) {
    if let Some(tx) = &*motor().tareas.lock().unwrap() {
        let _ = tx.send(t);
    }
}

fn avisar() {
    if let Some(f) = &*motor().avisar.lock().unwrap() {
        f();
    }
}

#[cfg(test)]
const PRUEBA: usize = 0x5052_5545;

/// Los eventos fabricados por programas (incluida esta app) pasan sin mirarse: evita ciclos.
fn ajeno(inyectado: bool, _extra: usize) -> bool {
    #[cfg(test)]
    if _extra == PRUEBA {
        return false;
    }
    inyectado
}

/// Sin aviso de una tecla durante este tiempo, se perdió su soltado (por ejemplo, al bloquear el equipo).
const PERDIDA: Duration = Duration::from_millis(1500);

impl Estado {
    /// Devuelve si la tecla se retiene. `vk` es el código de Windows.
    fn tecla(&mut self, t: Tecla, vk: u16, abajo: bool, ahora: Instant, mandar: &mut dyn FnMut(Tarea)) -> bool {
        let repetida = abajo && self.abajo.get(&t).is_some_and(|u| ahora - *u < PERDIDA);
        if abajo {
            self.abajo.insert(t, ahora);
        } else {
            self.abajo.remove(&t);
        }
        let nueva = abajo && !repetida;
        let origen = Origen::Tecla(t);
        match self.captura {
            Some(Captura::Tecla) if nueva => {
                self.captura = None;
                self.capturado = Some(Capturado::Tecla(t));
                self.retenidas.insert(origen, ());
                return true;
            }
            Some(Captura::Combinacion) => {
                let modificador = matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5);
                if nueva {
                    self.juntas.push(vk);
                    self.retenidas.insert(origen, ());
                }
                // Un modificador solo vale como tecla al soltarlo.
                if (nueva && !modificador) || (!abajo && self.juntas.contains(&vk)) {
                    self.captura = None;
                    self.capturado = Some(Capturado::Combinacion(std::mem::take(&mut self.juntas)));
                }
                if !abajo {
                    self.retenidas.remove(&origen);
                }
                return true;
            }
            Some(Captura::Macro) if !repetida => {
                let espera = self.ultimo.map_or(0, |u| (ahora - u).as_millis().min(60_000) as u32);
                self.ultimo = Some(ahora);
                // El primer paso no puede ser el soltado de una tecla anterior.
                if abajo || self.grabado.iter().any(|p| p.tecla == vk) {
                    self.grabado.push(Paso { tecla: vk, abajo, espera });
                }
                return false;
            }
            _ => {}
        }
        if nueva && self.ajustes.calor {
            *self.calor.teclas.entry(t).or_default() += 1;
            self.calor_nuevo = true;
        }
        // Ctrl + Alt + F12: escape si una asignación deja el teclado inusable.
        if nueva && t == 0x58 && [0x1D, EXT | 0x1D].iter().any(|c| self.abajo.contains_key(c)) && self.abajo.contains_key(&0x38) {
            self.pausado = !self.pausado;
            mandar(Tarea::SoltarTodo);
            return true;
        }
        self.asignada(origen, abajo, repetida, mandar)
    }

    fn asignada(&mut self, o: Origen, abajo: bool, repetida: bool, mandar: &mut dyn FnMut(Tarea)) -> bool {
        if !abajo {
            let r = self.retenidas.remove(&o).is_some();
            if r {
                mandar(Tarea::Arriba(o));
            }
            return r;
        }
        if repetida {
            let r = self.retenidas.contains_key(&o);
            if r {
                mandar(Tarea::Repite(o));
            }
            return r;
        }
        let a = match o {
            _ if self.pausado => None,
            Origen::Tecla(t) => self.ajustes.teclas.get(&t),
            Origen::Boton(b) | Origen::Propio(b) => self.ajustes.raton.get(&b),
        };
        let Some(a) = a else {
            self.retenidas.remove(&o);
            return false;
        };
        mandar(Tarea::Abajo(o, a.clone()));
        self.retenidas.insert(o, ());
        true
    }
}

extern "system" fn al_teclear(codigo: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if codigo == HC_ACTION as i32 {
        // SAFETY: Windows garantiza el puntero mientras dura la llamada.
        let k = unsafe { &*(l.0 as *const KBDLLHOOKSTRUCT) };
        if !ajeno(k.flags.contains(LLKHF_INJECTED), k.dwExtraInfo) && k.scanCode != 0 {
            let abajo = !k.flags.contains(LLKHF_UP);
            let mut e = motor().estado.lock().unwrap();
            let retener = if k.scanCode == CTRL_DE_ALTGR {
                e.captura.is_some_and(|c| c != Captura::Macro) || e.retenidas.contains_key(&Origen::Tecla(ALTGR)) || (!e.pausado && e.ajustes.teclas.contains_key(&ALTGR))
            } else {
                let t = (k.scanCode as Tecla & 0xFF) | if k.flags.contains(LLKHF_EXTENDED) { EXT } else { 0 };
                e.tecla(t, k.vkCode as u16, abajo, Instant::now(), &mut mandar)
            };
            let aviso = e.capturado.is_some() || e.captura == Some(Captura::Macro) || motor().mirando.load(Ordering::Relaxed);
            drop(e);
            if aviso {
                avisar();
            }
            if retener {
                return LRESULT(1);
            }
        }
    }
    unsafe { CallNextHookEx(None, codigo, w, l) }
}

extern "system" fn al_clic(codigo: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Los movimientos son la enorme mayoría: salen enseguida.
    if codigo == HC_ACTION as i32 && w.0 as u32 != WM_MOUSEMOVE {
        // SAFETY: Windows garantiza el puntero mientras dura la llamada.
        let m = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        let lateral = 3 + (m.mouseData >> 16) as u8;
        let b = match w.0 as u32 {
            WM_MBUTTONDOWN => Some((3, true)),
            WM_MBUTTONUP => Some((3, false)),
            WM_XBUTTONDOWN => Some((lateral, true)),
            WM_XBUTTONUP => Some((lateral, false)),
            _ => None,
        };
        if let Some((b, abajo)) = b
            && !ajeno(m.flags & LLMHF_INJECTED != 0, m.dwExtraInfo)
            && motor().estado.lock().unwrap().asignada(Origen::Boton(b), abajo, false, &mut mandar)
        {
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, codigo, w, l) }
}

fn escuchar(listo: Sender<bool>) {
    unsafe {
        let modulo = GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0));
        let Ok(g) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(al_teclear), modulo, 0) else {
            let _ = listo.send(false);
            return;
        };
        let m = motor().raton.load(Ordering::SeqCst).then(|| SetWindowsHookExW(WH_MOUSE_LL, Some(al_clic), modulo, 0).ok()).flatten();
        motor().hilo.store(GetCurrentThreadId(), Ordering::SeqCst);
        let mut msg = MSG::default();
        // Crea la cola de mensajes antes de avisar que está listo.
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
        let _ = listo.send(true);
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {}
        let _ = UnhookWindowsHookEx(g);
        if let Some(m) = m {
            let _ = UnhookWindowsHookEx(m);
        }
    }
}

/// Pone, saca o rehace el gancho según haga falta. Sin nada que hacer no queda ninguno.
fn acomodar() -> bool {
    static UNO: Mutex<Option<std::thread::JoinHandle<()>>> = Mutex::new(None);
    let mut hilo = UNO.lock().unwrap();
    let m = motor();
    let (hace_falta, raton) = {
        let e = m.estado.lock().unwrap();
        (e.ajustes.asigna() || e.ajustes.calor || e.captura.is_some(), !e.ajustes.raton.is_empty())
    };
    if hace_falta == hilo.is_some() && (!hace_falta || raton == m.raton.load(Ordering::SeqCst)) {
        return true;
    }
    if let Some(h) = hilo.take() {
        unsafe {
            let _ = PostThreadMessageW(m.hilo.swap(0, Ordering::SeqCst), WM_QUIT, WPARAM(0), LPARAM(0));
        }
        let _ = h.join();
        // Sin gancho no llegan los soltados.
        let mut e = m.estado.lock().unwrap();
        e.abajo.clear();
        e.retenidas.clear();
        mandar(Tarea::SoltarTodo);
    }
    if !hace_falta {
        return true;
    }
    m.raton.store(raton, Ordering::SeqCst);
    let (tx, rx) = channel();
    let h = std::thread::spawn(move || escuchar(tx));
    let bien = rx.recv().unwrap_or(false);
    if bien {
        *hilo = Some(h);
    }
    bien
}

thread_local! {
    /// Macros en marcha, por origen, con su freno.
    static MARCHA: RefCell<HashMap<Origen, (Arc<AtomicBool>, std::thread::JoinHandle<()>)>> = RefCell::default();
}

fn reproducir(m: Macro, freno: Arc<AtomicBool>) {
    let mut puestas: Vec<u16> = Vec::new();
    let dormir = |ms: u64| {
        let fin = Instant::now() + Duration::from_millis(ms);
        while !freno.load(Ordering::Relaxed) {
            let falta = fin.saturating_duration_since(Instant::now());
            if falta.is_zero() {
                return true;
            }
            std::thread::sleep(falta.min(Duration::from_millis(20)));
        }
        false
    };
    'todo: loop {
        for p in &m.pasos {
            if !dormir(p.espera as u64) {
                break 'todo;
            }
            acciones::teclas(&[p.tecla], p.abajo);
            puestas.retain(|t| *t != p.tecla);
            if p.abajo {
                puestas.push(p.tecla);
            }
        }
        // Un respiro mínimo: repetir sin pausa ahogaría al resto del sistema.
        if m.repetir == Repetir::UnaVez || !dormir(15) {
            break;
        }
    }
    acciones::teclas(&puestas, false);
}

fn atender(rx: Receiver<Tarea>) {
    let mut puestas: HashMap<Origen, Accion> = HashMap::new();
    let mut guardado = Instant::now();
    let frenar = |o: Option<Origen>| {
        MARCHA.with_borrow_mut(|m| {
            let l: Vec<Origen> = m.keys().filter(|k| o.is_none_or(|o| o == **k)).copied().collect();
            for k in l {
                let (f, h) = m.remove(&k).unwrap();
                f.store(true, Ordering::Relaxed);
                let _ = h.join();
            }
        })
    };
    let soltar = |a: &Accion| match a {
        Accion::Teclas(t) => acciones::teclas(t, false),
        Accion::Clic(n) => acciones::clic(*n, false),
        _ => {}
    };
    loop {
        let t = rx.recv_timeout(Duration::from_secs(30));
        match t {
            Ok(Tarea::Abajo(o, a)) => {
                match &a {
                    Accion::Teclas(t) => acciones::teclas(t, true),
                    Accion::Clic(n) => acciones::clic(*n, true),
                    Accion::Abrir(p) => drop(acciones::abrir(p)),
                    Accion::Texto(t) => acciones::escribir(t),
                    Accion::Macro(n) => {
                        let m = motor().estado.lock().unwrap().ajustes.macros.iter().find(|m| m.nombre == *n).cloned();
                        let corre = MARCHA.with_borrow(|l| l.get(&o).is_some_and(|x| !x.1.is_finished()));
                        match m {
                            Some(m) if corre && m.repetir == Repetir::Alternar => frenar(Some(o)),
                            Some(m) if !corre && !m.pasos.is_empty() => {
                                let f = Arc::new(AtomicBool::new(false));
                                let g = f.clone();
                                let h = std::thread::spawn(move || reproducir(m, g));
                                MARCHA.with_borrow_mut(|l| l.insert(o, (f, h)));
                            }
                            _ => {}
                        }
                    }
                    Accion::Nada | Accion::CicloDpi | Accion::Borrador => {}
                }
                if let Some(vieja) = puestas.insert(o, a) {
                    soltar(&vieja);
                }
            }
            Ok(Tarea::Repite(o)) => {
                if let Some(Accion::Teclas(t)) = puestas.get(&o)
                    && let Some(u) = t.last()
                {
                    acciones::teclas(&[*u], true);
                }
            }
            Ok(Tarea::Arriba(o)) => {
                let Some(a) = puestas.remove(&o) else { continue };
                soltar(&a);
                if let Accion::Macro(n) = &a {
                    // El candado se suelta antes de esperar a que la macro termine.
                    let mantener = motor().estado.lock().unwrap().ajustes.macros.iter().any(|m| m.nombre == *n && m.repetir == Repetir::Mantener);
                    if mantener {
                        frenar(Some(o));
                    }
                }
            }
            Ok(Tarea::SoltarTodo) => {
                frenar(None);
                puestas.drain().for_each(|(_, a)| soltar(&a));
                avisar();
            }
            Ok(Tarea::Salir) | Err(RecvTimeoutError::Disconnected) => {
                frenar(None);
                puestas.drain().for_each(|(_, a)| soltar(&a));
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if guardado.elapsed() > Duration::from_secs(30) {
            guardado = Instant::now();
            guardar_calor();
        }
    }
}

fn guardar_calor() {
    let c = {
        let mut e = motor().estado.lock().unwrap();
        std::mem::take(&mut e.calor_nuevo).then(|| e.calor.clone())
    };
    if let Some(c) = c {
        c.guardar();
    }
}

/// La ventana pide a Windows el teclado y el mouse «en crudo», y mientras está al frente eso deja
/// a los ganchos de este mismo programa sin avisos. No hace falta: la escritura llega por otro lado.
pub fn soltar_crudo() {
    use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
    // Página 1: 2 es mouse y 6, teclado.
    let l = [2, 6].map(|u| RAWINPUTDEVICE { usUsagePage: 1, usUsage: u, dwFlags: RIDEV_REMOVE, ..Default::default() });
    let _ = unsafe { RegisterRawInputDevices(&l, size_of::<RAWINPUTDEVICE>() as u32) };
}

/// Acción de un botón que avisa el propio mouse (G309).
pub fn propio(boton: u8, a: Option<&Accion>) {
    mandar(match a {
        Some(a) => Tarea::Abajo(Origen::Propio(boton), a.clone()),
        None => Tarea::Arriba(Origen::Propio(boton)),
    });
}

pub struct Control {
    hilo: Option<std::thread::JoinHandle<()>>,
    simulado: bool,
}

/// Lo que mira la interfaz.
pub struct Mirada {
    pub pausado: bool,
    pub grabado: usize,
    pub calor: Calor,
    pub abajo: Vec<Tecla>,
}

impl Control {
    pub fn iniciar(a: &Ajustes, avisar: impl Fn() + Send + 'static) -> Self {
        let m = motor();
        let (tx, rx) = channel();
        *m.tareas.lock().unwrap() = Some(tx);
        *m.avisar.lock().unwrap() = Some(Box::new(avisar));
        m.estado.lock().unwrap().calor = Calor::leer();
        let hilo = Some(std::thread::spawn(move || atender(rx)));
        let c = Self { hilo, simulado: false };
        c.aplicar(a);
        c
    }

    /// Sin gancho y con un mapa de calor inventado.
    pub fn simulado(a: &Ajustes) -> Self {
        let mut e = motor().estado.lock().unwrap();
        e.ajustes = a.clone();
        let muestra = "eeeeeeeeeeeeaaaaaaaaaaaaoooooooossssssssnnnnnnrrrrrriiiiiilllllddddtttttccccuuuummmppbgvyqhfzjx";
        let filas: [(&str, Tecla); 3] = [("qwertyuiop", 0x10), ("asdfghjklñ", 0x1E), ("zxcvbnm", 0x2C)];
        for c in muestra.chars() {
            for (f, base) in filas {
                if let Some(i) = f.chars().position(|x| x == c) {
                    *e.calor.teclas.entry(base + i as Tecla).or_default() += 37;
                }
            }
        }
        e.calor.teclas.extend([(0x39, 640), (0x0E, 210), (0x1C, 95), (0x2A, 88), (0x1D, 70)]);
        e.calor.desde = 1_766_000_000;
        Self { hilo: None, simulado: true }
    }

    /// `false` si Windows no dejó poner el gancho.
    pub fn aplicar(&self, a: &Ajustes) -> bool {
        {
            let mut e = motor().estado.lock().unwrap();
            if a.calor && e.calor.desde == 0 {
                e.calor.desde = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            }
            e.ajustes = a.clone();
        }
        self.simulado || acomodar()
    }

    pub fn capturar(&self, c: Option<Captura>) -> bool {
        {
            let mut e = motor().estado.lock().unwrap();
            e.captura = c;
            e.capturado = None;
            e.juntas.clear();
            if c.is_some() {
                e.grabado.clear();
                e.ultimo = None;
            }
        }
        // El gancho se saca recién cuando ya no hay teclas retenidas: ver `tomar`.
        self.simulado || c.is_none() || acomodar()
    }

    /// Lo capturado, una sola vez.
    pub fn tomar(&self) -> Option<Capturado> {
        motor().estado.lock().unwrap().capturado.take()
    }

    /// Saca el gancho si ya nadie lo usa. Se llama en cada cuadro.
    pub fn reposar(&self) {
        let quieto = {
            let e = motor().estado.lock().unwrap();
            e.captura.is_none() && e.abajo.is_empty()
        };
        if quieto && !self.simulado {
            acomodar();
        }
    }

    /// Termina la grabación. Las teclas que siguieran apretadas se sueltan al final.
    pub fn grabado(&self) -> Vec<Paso> {
        let mut e = motor().estado.lock().unwrap();
        e.captura = None;
        completar(std::mem::take(&mut e.grabado))
    }

    pub fn mirar(&self) -> Mirada {
        let e = motor().estado.lock().unwrap();
        Mirada { pausado: e.pausado, grabado: e.grabado.len(), calor: e.calor.clone(), abajo: e.abajo.keys().copied().collect() }
    }

    pub fn mostrar(&self, si: bool) {
        motor().mirando.store(si, Ordering::Relaxed);
    }

    pub fn pausar(&self, si: bool) {
        motor().estado.lock().unwrap().pausado = si;
        mandar(Tarea::SoltarTodo);
    }

    pub fn borrar_calor(&self) {
        let c = {
            let mut e = motor().estado.lock().unwrap();
            e.calor = Calor { desde: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), ..Default::default() };
            e.calor_nuevo = false;
            e.calor.clone()
        };
        if !self.simulado {
            c.guardar();
        }
    }

    /// Suelta todo, guarda el conteo y saca el gancho.
    pub fn cerrar(&mut self) {
        let Some(h) = self.hilo.take() else { return };
        {
            let mut e = motor().estado.lock().unwrap();
            e.ajustes = Ajustes::default();
            e.captura = None;
        }
        acomodar();
        mandar(Tarea::Salir);
        let _ = h.join();
        *motor().tareas.lock().unwrap() = None;
        guardar_calor();
    }
}

fn completar(mut p: Vec<Paso>) -> Vec<Paso> {
    let mut puestas: Vec<u16> = Vec::new();
    for x in &p {
        puestas.retain(|t| *t != x.tecla);
        if x.abajo {
            puestas.push(x.tecla);
        }
    }
    p.extend(puestas.into_iter().rev().map(|tecla| Paso { tecla, abajo: false, espera: 10 }));
    p
}

/// Nombre de una tecla física según el idioma del teclado.
pub fn nombre(t: Tecla) -> String {
    let fijo = match t {
        0x01 => "Esc",
        0x0E => "Retroceso",
        0x0F => "Tab",
        0x1C => "Intro",
        0x1D => "Ctrl",
        0x11D => "Ctrl der.",
        0x2A => "Mayús",
        0x36 | 0x136 => "Mayús der.",
        0x37 => "Num *",
        0x38 => "Alt",
        0x138 => "Alt Gr",
        0x39 => "Espacio",
        0x3A => "Bloq Mayús",
        0x3B..=0x44 => return format!("F{}", t - 0x3A),
        0x57 => "F11",
        0x58 => "F12",
        0x64..=0x6E => return format!("F{}", t - 0x57),
        0x76 => "F24",
        0x45 => "Pausa",
        0x145 => "Bloq Num",
        0x46 => "Bloq Despl",
        0x137 => "Impr Pant",
        0x47..=0x49 => return format!("Num {}", t - 0x40),
        0x4B..=0x4D => return format!("Num {}", t - 0x47),
        0x4F..=0x51 => return format!("Num {}", t - 0x4E),
        0x4A => "Num -",
        0x4E => "Num +",
        0x52 => "Num 0",
        0x53 => "Num .",
        0x11C => "Num Intro",
        0x135 => "Num /",
        0x147 => "Inicio",
        0x148 => "Arriba",
        0x149 => "Re Pág",
        0x14B => "Izquierda",
        0x14D => "Derecha",
        0x14F => "Fin",
        0x150 => "Abajo",
        0x151 => "Av Pág",
        0x152 => "Insertar",
        0x153 => "Suprimir",
        0x15B => "Windows",
        0x15C => "Windows der.",
        0x15D => "Menú",
        0x110 => "Pista anterior",
        0x119 => "Pista siguiente",
        0x120 => "Silenciar",
        0x121 => "Calculadora",
        0x122 => "Reproducir",
        0x124 => "Detener",
        0x12E => "Bajar volumen",
        0x130 => "Subir volumen",
        _ => "",
    };
    if !fijo.is_empty() {
        return fijo.into();
    }
    unsafe {
        let idioma = GetKeyboardLayout(0);
        let vk = MapVirtualKeyExW((t & 0xFF) as u32, MAPVK_VSC_TO_VK_EX, Some(idioma));
        // El bit alto marca las teclas muertas, como la tilde.
        match char::from_u32(MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, Some(idioma)) & 0x7FFF).filter(|c| !c.is_control()) {
            Some(c) => c.to_uppercase().to_string(),
            None => format!("Tecla {t:#05x}"),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn probar(a: Ajustes, eventos: &[(Tecla, u16, bool, u64)]) -> (Estado, Vec<bool>, Vec<String>) {
        let mut e = Estado { ajustes: a, ..Default::default() };
        let (base, mut tareas, mut r) = (Instant::now(), vec![], vec![]);
        for (t, vk, abajo, ms) in eventos {
            r.push(e.tecla(*t, *vk, *abajo, base + Duration::from_millis(*ms), &mut |t| {
                tareas.push(match t {
                    Tarea::Abajo(_, a) => format!("+{}", a.nombre()),
                    Tarea::Repite(_) => "=".into(),
                    Tarea::Arriba(_) => "-".into(),
                    Tarea::SoltarTodo => "todo".into(),
                    Tarea::Salir => "salir".into(),
                })
            }));
        }
        (e, r, tareas)
    }

    fn con(t: Tecla, a: Accion) -> Ajustes {
        Ajustes { teclas: [(t, a)].into(), calor: true, ..Default::default() }
    }

    #[test]
    fn reasignar_y_contar() {
        let a = con(0x3A, Accion::Teclas(vec![0x1B]));
        let (e, r, t) = probar(a, &[(0x3A, 0x14, true, 0), (0x3A, 0x14, true, 500), (0x3A, 0x14, false, 520), (0x1E, 0x41, true, 600), (0x1E, 0x41, false, 650)]);
        assert_eq!(r, [true, true, true, false, false]);
        assert_eq!(t.len(), 3, "{t:?}");
        assert_eq!((t[1].as_str(), t[2].as_str()), ("=", "-"));
        // Mantenerla apretada cuenta una sola vez.
        assert_eq!(e.calor.teclas, [(0x3A, 1), (0x1E, 1)].into());
    }

    #[test]
    fn soltado_perdido() {
        let (e, ..) = probar(con(0x3A, Accion::Nada), &[(0x1E, 0x41, true, 0), (0x1E, 0x41, true, 5000)]);
        assert_eq!(e.calor.teclas[&0x1E], 2);
    }

    #[test]
    fn escape_de_emergencia() {
        let a = con(0x1E, Accion::Nada);
        let (e, r, _) = probar(a, &[(0x1D, 0xA2, true, 0), (0x38, 0xA4, true, 10), (0x58, 0x7B, true, 20), (0x1E, 0x41, true, 30)]);
        assert!(e.pausado);
        assert_eq!(r, [false, false, true, false]);
    }

    #[test]
    fn capturas() {
        let mut e = Estado { captura: Some(Captura::Combinacion), ..Default::default() };
        let b = Instant::now();
        let mut nada = |_| {};
        assert!(e.tecla(0x1D, 0xA2, true, b, &mut nada));
        assert_eq!(e.capturado, None);
        assert!(e.tecla(0x2E, 0x43, true, b, &mut nada));
        assert_eq!(e.capturado.take(), Some(Capturado::Combinacion(vec![0xA2, 0x43])));
        // Lo que quedó apretado se retiene hasta soltarlo.
        assert!(e.tecla(0x2E, 0x43, false, b, &mut nada));
        assert!(e.tecla(0x1D, 0xA2, false, b, &mut nada));
        assert!(!e.tecla(0x2E, 0x43, true, b, &mut nada));

        e = Estado { captura: Some(Captura::Macro), ..Default::default() };
        // El soltado del clic o tecla que inició la grabación no entra.
        e.tecla(0x1C, 0x0D, false, b, &mut nada);
        e.tecla(0x1E, 0x41, true, b + Duration::from_millis(100), &mut nada);
        e.tecla(0x1E, 0x41, false, b + Duration::from_millis(180), &mut nada);
        e.tecla(0x1F, 0x53, true, b + Duration::from_millis(200), &mut nada);
        let p = completar(e.grabado);
        assert_eq!(p.iter().map(|p| (p.tecla, p.abajo)).collect::<Vec<_>>(), [(0x41, true), (0x41, false), (0x53, true), (0x53, false)]);
        assert_eq!(p[1].espera, 80);
    }

    #[test]
    fn nombres() {
        assert_eq!([0x3B, 0x44, 0x58, 0x47, 0x4D, 0x51].map(nombre), ["F1", "F10", "F12", "Num 7", "Num 6", "Num 3"]);
        assert_eq!(nombre(0x1E).chars().count(), 1);
        let t = serde_json::to_string(&con(0x3A, Accion::Macro("a".into()))).unwrap();
        assert_eq!(serde_json::from_str::<Ajustes>(&t).unwrap(), con(0x3A, Accion::Macro("a".into())));
    }

    /// Con una ventana propia al frente que escucha en crudo, como la de la app: F23 no hace nada visible.
    #[test]
    #[ignore]
    fn cuenta_con_la_ventana_al_frente() {
        use windows::Win32::UI::Input::*;
        use windows::core::w;
        let mut c = Control::iniciar(&Ajustes { calor: true, ..Default::default() }, || {});
        unsafe {
            let v = CreateWindowExW(Default::default(), w!("STATIC"), w!("prueba"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 200, 80, None, None, None, None).unwrap();
            let atender = |ms: u64| {
                let fin = Instant::now() + Duration::from_millis(ms);
                let mut m = MSG::default();
                while Instant::now() < fin {
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            };
            let _ = SetForegroundWindow(v);
            atender(200);
            let al_frente = GetForegroundWindow() == v;
            let contar = || {
                let n = || motor().estado.lock().unwrap().calor.teclas.get(&0x6E).copied().unwrap_or(0);
                let antes = n();
                for f in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
                    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0x86), wScan: 0x6E, dwFlags: f, dwExtraInfo: PRUEBA, ..Default::default() } } };
                    SendInput(&[i], size_of::<INPUT>() as i32);
                    atender(80);
                }
                n() - antes
            };
            let l = [2, 6].map(|u| RAWINPUTDEVICE { usUsagePage: 1, usUsage: u, dwFlags: RIDEV_DEVNOTIFY, hwndTarget: v });
            RegisterRawInputDevices(&l, size_of::<RAWINPUTDEVICE>() as u32).unwrap();
            let con_crudo = contar();
            soltar_crudo();
            let sin_crudo = contar();
            let _ = DestroyWindow(v);
            c.cerrar();
            println!("al frente: {al_frente}; contó {con_crudo} escuchando en crudo y {sin_crudo} después");
            assert_eq!(sin_crudo, 1);
        }
    }

    /// Con el gancho real: F23 se convierte en F24 y una macro corre. No escribe nada visible.
    #[test]
    #[ignore]
    fn gancho_real() {
        let pulsar = |scan: u16, vk: u16, arriba: bool| unsafe {
            let f = if arriba { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
            let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: f, dwExtraInfo: PRUEBA, ..Default::default() } } };
            SendInput(&[i], size_of::<INPUT>() as i32);
        };
        let baja = |vk: i32| unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0;
        let espera = || std::thread::sleep(Duration::from_millis(120));
        let m = Macro { nombre: "m".into(), pasos: vec![Paso { tecla: 0x87, abajo: true, espera: 0 }, Paso { tecla: 0x87, abajo: false, espera: 300 }], repetir: Repetir::Mantener };
        let mut a = Ajustes { teclas: [(0x6E, Accion::Teclas(vec![0x87])), (0x6D, Accion::Macro("m".into()))].into(), macros: vec![m], ..Default::default() };
        let mut c = Control::iniciar(&a, || {});
        pulsar(0x6E, 0x86, false);
        espera();
        assert!(baja(0x87) && !baja(0x86), "F23 debe llegar como F24");
        pulsar(0x6E, 0x86, true);
        espera();
        assert!(!baja(0x87));
        pulsar(0x6D, 0x85, false);
        espera();
        assert!(baja(0x87), "la macro debe apretar F24");
        pulsar(0x6D, 0x85, true);
        espera();
        assert!(!baja(0x87), "al soltar, la macro debe terminar y soltar");
        a.teclas.clear();
        assert!(c.aplicar(&a));
        assert_eq!(motor().hilo.load(Ordering::SeqCst), 0, "sin asignaciones no queda gancho");
        c.cerrar();
    }
}
