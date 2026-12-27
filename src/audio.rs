//! Salidas y micrófonos de Windows (Core Audio): volumen, silencio, balance,
//! dispositivo predeterminado, medidor y prueba.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::core::{PWSTR, Result as WR};

use crate::politica::{self, Politica, Valor};
use crate::retorno::{Controles, Retorno};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dispositivo {
    pub id: String,
    pub nombre: String,
    pub salida: bool,
    /// 0 a 1.
    pub volumen: f32,
    pub silencio: bool,
    /// -1 izquierda, 1 derecha. `None` si no es estéreo.
    pub balance: Option<f32>,
    pub predeterminado: bool,
    pub llamadas: bool,
    pub canales: String,
    /// Micrófono que el propio aparato mezcla en esta salida.
    pub retorno: Option<Retorno>,
    pub avanzado: Avanzado,
}

/// Opciones del panel de sonido. `None` si el dispositivo no las tiene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Avanzado {
    pub escuchar: bool,
    /// Salida por la que se escucha; vacío es la predeterminada.
    pub escuchar_por: String,
    /// (bits, Hz).
    pub formato: (u16, u32),
    pub formatos: Vec<(u16, u32)>,
    pub exclusivo: bool,
    pub prioridad: bool,
    pub mejoras: Option<bool>,
    pub sonoridad: Option<bool>,
    pub agc: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Opcion {
    Escuchar(bool),
    EscucharPor(String),
    Formato(u16, u32),
    Exclusivo(bool),
    Prioridad(bool),
    Mejoras(bool),
    Sonoridad(bool),
    Agc(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Orden {
    Volumen(String, f32),
    Silencio(String, bool),
    Balance(String, f32),
    Retorno(String, f32),
    SilenciarRetorno(String, bool),
    Predeterminado(String),
    Llamadas(String),
    Opcion(String, Opcion),
    /// Salida: suena un tono. Micrófono: lo abre para ver su nivel.
    Probar(String),
    DejarDeProbar,
    /// La página está a la vista: solo entonces se miden los niveles y se consulta seguido.
    Activa(bool),
}

#[derive(Default)]
pub struct Vista {
    pub lista: Vec<Dispositivo>,
    /// Nivel de cada dispositivo de `lista`, de 0 a 1.
    pub niveles: Vec<f32>,
    pub probando: Option<String>,
    pub error: Option<String>,
    pub pendientes: usize,
}

struct Abierto {
    info: Dispositivo,
    dev: IMMDevice,
    vol: IAudioEndpointVolume,
    medidor: IAudioMeterInformation,
    agc: Option<IAudioAutoGainControl>,
    retorno: Option<Controles>,
}

unsafe fn tomar(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

fn canales(d: &IMMDevice) -> WR<String> {
    unsafe {
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let n = (*f).nChannels;
        CoTaskMemFree(Some(f as _));
        Ok(match n {
            1 => "Mono".into(),
            2 => "Estéreo".into(),
            n => format!("{n} canales"),
        })
    }
}

/// Lee las opciones que pueden cambiar; los formatos admitidos se conservan.
fn leer_avanzado(p: &Politica, a: &mut Abierto) {
    let id = a.info.id.clone();
    let v = &mut a.info.avanzado;
    if !a.info.salida {
        v.escuchar = p.leer(&id, politica::ESCUCHAR) == Valor::Si(true);
        v.escuchar_por = match p.leer(&id, politica::ESCUCHAR_POR) {
            Valor::Texto(t) => t,
            _ => String::new(),
        };
    }
    if let Ok(f) = p.formato_actual(&id) {
        v.formato = f;
    }
    v.exclusivo = p.exclusivo(&id, politica::EXCLUSIVO);
    v.prioridad = p.exclusivo(&id, politica::PRIORIDAD);
    v.mejoras = p.mejoras(&id);
    v.sonoridad = p.sonoridad(&id);
    v.agc = a.agc.as_ref().and_then(|g| unsafe { g.GetEnabled() }.ok()).map(|b| b.as_bool());
}

fn poner_opcion(p: &Politica, a: &Abierto, o: &Opcion) -> WR<()> {
    let id = &a.info.id;
    match o {
        Opcion::Escuchar(s) => p.poner(id, politica::ESCUCHAR, &Valor::Si(*s)),
        Opcion::EscucharPor(d) => {
            let v = if d.is_empty() { Valor::Nada } else { Valor::Texto(d.clone()) };
            p.poner(id, politica::ESCUCHAR_POR, &v)
        }
        Opcion::Formato(bits, hz) => p.poner_formato(id, (*bits, *hz)),
        Opcion::Exclusivo(s) => p.poner(id, politica::EXCLUSIVO, &Valor::Numero(*s as u32)),
        Opcion::Prioridad(s) => p.poner(id, politica::PRIORIDAD, &Valor::Numero(*s as u32)),
        Opcion::Mejoras(s) => p.poner(id, politica::SIN_MEJORAS, &Valor::Numero(!*s as u32)),
        Opcion::Sonoridad(s) => p.poner(id, politica::SONORIDAD, &Valor::Si(*s)),
        Opcion::Agc(s) => match &a.agc {
            Some(g) => unsafe { g.SetEnabled(*s, None) },
            None => Ok(()),
        },
    }
}

/// Convierte los dos canales en (volumen, balance).
fn a_balance(i: f32, d: f32) -> f32 {
    let m = i.max(d);
    if m <= 0.0 { 0.0 } else { (d - i) / m }
}

fn a_canales(volumen: f32, balance: f32) -> (f32, f32) {
    (volumen * (1.0 - balance).min(1.0), volumen * (1.0 + balance).min(1.0))
}

fn leer_volumen(v: &IAudioEndpointVolume, salida: bool) -> WR<(f32, bool, Option<f32>)> {
    unsafe {
        let balance = if salida && v.GetChannelCount()? == 2 {
            Some(a_balance(v.GetChannelVolumeLevelScalar(0)?, v.GetChannelVolumeLevelScalar(1)?))
        } else {
            None
        };
        Ok((v.GetMasterVolumeLevelScalar()?, v.GetMute()?.as_bool(), balance))
    }
}

fn enumerar(en: &IMMDeviceEnumerator, pol: &Politica, previos: Vec<Abierto>) -> WR<Vec<Abierto>> {
    let mut previos = previos;
    let mut r = Vec::new();
    for flujo in [eRender, eCapture] {
        let salida = flujo == eRender;
        let defecto = |rol| unsafe {
            en.GetDefaultAudioEndpoint(flujo, rol).and_then(|d| d.GetId()).map(|p| tomar(p)).unwrap_or_default()
        };
        let (general, llamadas) = (defecto(eMultimedia), defecto(eCommunications));
        let lista = unsafe { en.EnumAudioEndpoints(flujo, DEVICE_STATE_ACTIVE)? };
        for i in 0..unsafe { lista.GetCount()? } {
            // Un dispositivo que se desconecta a mitad no debe ocultar a los demás.
            let uno = (|| -> WR<Abierto> {
                let dev = unsafe { lista.Item(i)? };
                let id = unsafe { tomar(dev.GetId()?) };
                let mut a = match previos.iter().position(|p| p.info.id == id) {
                    Some(k) => previos.swap_remove(k),
                    None => unsafe {
                        let nombre = dev.OpenPropertyStore(STGM_READ)?.GetValue(&PKEY_Device_FriendlyName)?.to_string();
                        let formatos = pol.formatos(&id, &dev).map(|f| f.1).unwrap_or_default();
                        Abierto {
                            info: Dispositivo {
                                id,
                                nombre,
                                salida,
                                volumen: 0.0,
                                silencio: false,
                                balance: None,
                                predeterminado: false,
                                llamadas: false,
                                canales: canales(&dev).unwrap_or_default(),
                                retorno: None,
                                avanzado: Avanzado { formatos, ..Default::default() },
                            },
                            vol: dev.Activate(CLSCTX_ALL, None)?,
                            medidor: dev.Activate(CLSCTX_ALL, None)?,
                            agc: if salida { None } else { politica::buscar_agc(&dev) },
                            retorno: if salida { Controles::buscar(&dev) } else { None },
                            dev,
                        }
                    },
                };
                (a.info.volumen, a.info.silencio, a.info.balance) = leer_volumen(&a.vol, salida)?;
                a.info.retorno = a.retorno.as_ref().map(|r| r.leer());
                a.info.predeterminado = a.info.id == general;
                a.info.llamadas = a.info.id == llamadas;
                leer_avanzado(pol, &mut a);
                Ok(a)
            })();
            r.extend(uno);
        }
    }
    // Orden estable: salidas primero y por nombre.
    r.sort_by(|a, b| (!a.info.salida, &a.info.nombre).cmp(&(!b.info.salida, &b.info.nombre)));
    Ok(r)
}

/// Dos notas suaves en estéreo.
fn tono(d: &IMMDevice, fuerza: f32) -> WR<IAudioClient> {
    const HZ: u32 = 48_000;
    let f = WAVEFORMATEX {
        wFormatTag: 3, // WAVE_FORMAT_IEEE_FLOAT
        nChannels: 2,
        nSamplesPerSec: HZ,
        nAvgBytesPerSec: HZ * 8,
        nBlockAlign: 8,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    unsafe {
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let marcas = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, marcas, 10_000_000, 0, &f, None)?;
        let r: IAudioRenderClient = c.GetService()?;
        let n = c.GetBufferSize()?.min(HZ);
        let datos = std::slice::from_raw_parts_mut(r.GetBuffer(n)? as *mut f32, n as usize * 2);
        for (i, m) in datos.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let t = i as f32 / HZ as f32;
            let (nota, t0) = if t < 0.3 { (587.3, 0.0) } else { (880.0, 0.3) };
            let t = t - t0;
            // Ataque corto y caída exponencial, para que no haga chasquidos.
            *m = [(t * nota * std::f32::consts::TAU).sin() * (t * 200.0).min(1.0) * (-7.0 * t).exp() * fuerza; 2];
        }
        r.ReleaseBuffer(n, 0)?;
        c.Start()?;
        Ok(c)
    }
}

/// El medidor de un micrófono solo marca si alguien lo tiene abierto. El sonido se descarta.
fn escuchar(d: &IMMDevice) -> WR<IAudioClient> {
    unsafe {
        let c: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = c.GetMixFormat()?;
        let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, f, None);
        CoTaskMemFree(Some(f as _));
        r?;
        c.Start()?;
        Ok(c)
    }
}

struct Prueba {
    id: String,
    cliente: IAudioClient,
    fin: Instant,
}

impl Drop for Prueba {
    fn drop(&mut self) {
        unsafe {
            let _ = self.cliente.Stop();
        }
    }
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
            .name("audio".into())
            .spawn(move || {
                if let Err(e) = hilo(&v, rx, avisar) {
                    v.lock().unwrap().error = Some(e.message());
                }
            })
            .expect("no se pudo crear el hilo de audio");
        Self { vista, tx }
    }

    pub fn enviar(&self, vista: &mut Vista, o: Orden) {
        vista.pendientes += 1;
        let _ = self.tx.send(o);
    }
}

/// Fuera de las páginas de sonido solo se mira qué hay conectado, para el menú.
const REPOSO: Duration = Duration::from_secs(5);

fn hilo(vista: &Mutex<Vista>, rx: Receiver<Orden>, avisar: impl Fn()) -> WR<()> {
    let en: IMMDeviceEnumerator = unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?
    };
    let pol = Politica::nueva()?;
    let mut abiertos: Vec<Abierto> = Vec::new();
    let mut prueba: Option<Prueba> = None;
    let mut activa = false;
    let mut proximo = Instant::now();
    loop {
        let espera = if activa { Duration::from_millis(50) } else { REPOSO };
        let mut cola = Vec::new();
        match rx.recv_timeout(espera) {
            Ok(o) => {
                cola.push(o);
                cola.extend(rx.try_iter());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let atendidas = cola.len();
        let mut error = None;
        for (i, o) in cola.iter().enumerate() {
            // Al arrastrar llegan muchas órdenes iguales seguidas: vale la última.
            let repetida = match (o, cola.get(i + 1)) {
                (Orden::Volumen(a, _), Some(Orden::Volumen(b, _))) | (Orden::Balance(a, _), Some(Orden::Balance(b, _))) | (Orden::Retorno(a, _), Some(Orden::Retorno(b, _))) => a == b,
                _ => false,
            };
            if repetida {
                continue;
            }
            let buscar = |id: &str| {
                abiertos.iter().find(|a| a.info.id == id).ok_or(windows::core::Error::from(AUDCLNT_E_DEVICE_INVALIDATED))
            };
            let nada = std::ptr::null();
            let r = (|| -> WR<()> {
                match o {
                    Orden::Volumen(id, v) => unsafe { buscar(id)?.vol.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), nada) },
                    Orden::Silencio(id, s) => unsafe { buscar(id)?.vol.SetMute(*s, nada) },
                    Orden::Balance(id, b) => unsafe {
                        let v = &buscar(id)?.vol;
                        let (i, d) = a_canales(v.GetMasterVolumeLevelScalar()?, b.clamp(-1.0, 1.0));
                        v.SetChannelVolumeLevelScalar(0, i, nada)?;
                        v.SetChannelVolumeLevelScalar(1, d, nada)
                    },
                    Orden::Retorno(id, v) => buscar(id)?.retorno.as_ref().map_or(Ok(()), |r| r.poner(*v)),
                    Orden::SilenciarRetorno(id, s) => buscar(id)?.retorno.as_ref().map_or(Ok(()), |r| r.silenciar(*s)),
                    Orden::Predeterminado(id) => pol.predeterminado(id, &[eConsole, eMultimedia]),
                    Orden::Llamadas(id) => pol.predeterminado(id, &[eCommunications]),
                    Orden::Opcion(id, o) => poner_opcion(&pol, buscar(id)?, o),
                    Orden::Probar(id) => {
                        prueba = None;
                        let a = buscar(id)?;
                        let (cliente, dura) = if a.info.salida { (tono(&a.dev, 0.2)?, 1) } else { (escuchar(&a.dev)?, 60) };
                        prueba = Some(Prueba { id: id.clone(), cliente, fin: Instant::now() + Duration::from_secs(dura) });
                        Ok(())
                    }
                    Orden::DejarDeProbar => {
                        prueba = None;
                        Ok(())
                    }
                    Orden::Activa(a) => {
                        activa = *a;
                        if !activa {
                            prueba = None;
                        }
                        Ok(())
                    }
                }
            })();
            if let Err(e) = r {
                error = Some(e.message());
            }
            proximo = Instant::now();
        }
        prueba = prueba.filter(|p| Instant::now() < p.fin);
        let releido = Instant::now() >= proximo;
        if releido {
            abiertos = enumerar(&en, &pol, abiertos)?;
            proximo = Instant::now() + if activa { Duration::from_secs(1) } else { REPOSO };
        }
        let niveles: Vec<f32> = if activa {
            abiertos.iter().map(|a| unsafe { a.medidor.GetPeakValue() }.unwrap_or(0.0)).collect()
        } else {
            Vec::new()
        };
        let mut v = vista.lock().unwrap();
        v.pendientes = v.pendientes.saturating_sub(atendidas);
        let probando = prueba.as_ref().map(|p| p.id.clone());
        let mut cambio = atendidas > 0 || v.probando != probando;
        v.probando = probando;
        if atendidas > 0 {
            v.error = error;
        }
        if releido && v.pendientes == 0 {
            let lista: Vec<_> = abiertos.iter().map(|a| a.info.clone()).collect();
            cambio |= v.lista != lista;
            v.lista = lista;
        }
        if v.lista.len() == niveles.len() {
            // Baja suave, como un vúmetro; en silencio no se repinta nada.
            let viejos = std::mem::take(&mut v.niveles);
            v.niveles = niveles.iter().enumerate().map(|(i, n)| n.max(viejos.get(i).unwrap_or(&0.0) * 0.8 - 0.002)).collect();
            cambio |= v.niveles.iter().enumerate().any(|(i, n)| (n - viejos.get(i).unwrap_or(&0.0)).abs() > 0.002);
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
    fn balance_ida_y_vuelta() {
        for b in [-1.0f32, -0.4, 0.0, 0.25, 1.0] {
            let (i, d) = a_canales(0.6, b);
            assert!((i.max(d) - 0.6).abs() < 1e-6 && (a_balance(i, d) - b).abs() < 1e-5);
        }
        assert_eq!(a_balance(0.0, 0.0), 0.0);
    }

    /// Usa los dispositivos reales sin sonar ni cambiar nada: repone lo mismo que había.
    #[test]
    #[ignore]
    fn dispositivos_reales() {
        let en: IMMDeviceEnumerator = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap()
        };
        let pol = Politica::nueva().unwrap();
        let antes = enumerar(&en, &pol, Vec::new()).unwrap();
        for a in &antes {
            println!("{:?}", a.info);
        }
        for a in antes.iter().filter(|a| a.info.predeterminado) {
            pol.predeterminado(&a.info.id, &[eConsole, eMultimedia]).unwrap();
        }
        for a in antes.iter().filter(|a| a.info.llamadas) {
            pol.predeterminado(&a.info.id, &[eCommunications]).unwrap();
        }
        // Volumen: solo en el micrófono de la Kiyo.
        if let Some(k) = antes.iter().find(|a| !a.info.salida && a.info.nombre.contains("Kiyo")) {
            let v = k.info.volumen;
            let otro = if v > 0.5 { v - 0.1 } else { v + 0.1 };
            unsafe {
                k.vol.SetMasterVolumeLevelScalar(otro, std::ptr::null()).unwrap();
                let leido = k.vol.GetMasterVolumeLevelScalar().unwrap();
                k.vol.SetMasterVolumeLevelScalar(v, std::ptr::null()).unwrap();
                assert!((leido - otro).abs() < 0.03);
            }
            let c = escuchar(&k.dev).unwrap();
            let mut pico = 0f32;
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(50));
                pico = pico.max(unsafe { k.medidor.GetPeakValue().unwrap() });
            }
            unsafe { c.Stop().unwrap() };
            println!("pico del micrófono de la Kiyo: {pico:.4}");
        }
        // Tono con fuerza 0: recorre todo el camino en silencio.
        for a in antes.iter().filter(|a| a.info.salida) {
            println!("tono mudo en {}: {:?}", a.info.nombre, tono(&a.dev, 0.0).map(|_| ()));
        }
        let ids: Vec<_> = antes.iter().map(|a| a.info.clone()).collect();
        let despues: Vec<_> = enumerar(&en, &pol, antes).unwrap().into_iter().map(|a| a.info).collect();
        for (a, d) in ids.iter().zip(&despues) {
            assert_eq!((&a.id, a.predeterminado, a.llamadas, a.silencio), (&d.id, d.predeterminado, d.llamadas, d.silencio));
            assert!((a.volumen - d.volumen).abs() < 0.02);
        }
    }

    /// Escucha el micrófono de la Kiyo por la salida muda de Voicemod: no suena en ningún lado.
    #[test]
    #[ignore]
    fn opciones_avanzadas_reales() {
        let en: IMMDeviceEnumerator = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap()
        };
        let pol = Politica::nueva().unwrap();
        let l = enumerar(&en, &pol, Vec::new()).unwrap();
        for a in &l {
            println!("{}: {:?}", a.info.nombre, a.info.avanzado);
        }
        let k = l.iter().find(|a| !a.info.salida && a.info.nombre.contains("Kiyo")).expect("sin Kiyo");
        let muda = l.iter().find(|a| a.info.nombre.contains("Dummy Output")).expect("sin salida muda");
        let antes = k.info.avanzado.clone();
        assert!(!antes.escuchar, "ya se estaba escuchando: no se toca");
        let pasos = [
            (Opcion::EscucharPor(muda.info.id.clone()), Opcion::EscucharPor(antes.escuchar_por.clone())),
            (Opcion::Escuchar(true), Opcion::Escuchar(false)),
            (Opcion::Exclusivo(!antes.exclusivo), Opcion::Exclusivo(antes.exclusivo)),
            (Opcion::Prioridad(!antes.prioridad), Opcion::Prioridad(antes.prioridad)),
            (Opcion::Mejoras(antes.mejoras == Some(false)), Opcion::Mejoras(antes.mejoras != Some(false))),
        ];
        let ida: Vec<_> = pasos.iter().map(|(o, _)| poner_opcion(&pol, k, o)).collect();
        let mut pico = 0f32;
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(50));
            pico = pico.max(unsafe { muda.medidor.GetPeakValue().unwrap() });
        }
        let cambiado = enumerar(&en, &pol, Vec::new()).unwrap();
        let cambiado = cambiado.iter().find(|a| a.info.id == k.info.id).unwrap().info.avanzado.clone();
        // Primero se restaura todo; recién después se comprueba.
        let vuelta: Vec<_> = pasos.iter().rev().map(|(_, o)| poner_opcion(&pol, k, o)).collect();
        let mismo = poner_opcion(&pol, k, &Opcion::Formato(antes.formato.0, antes.formato.1));
        std::thread::sleep(Duration::from_millis(300));
        let fin = enumerar(&en, &pol, Vec::new()).unwrap();
        let fin = fin.iter().find(|a| a.info.id == k.info.id).unwrap().info.avanzado.clone();
        println!("ida {ida:?}\nvuelta {vuelta:?}\nformato {mismo:?}\ncambiado {cambiado:?}\npico en la salida muda {pico:.4}");
        assert_eq!(antes, fin);
        assert!(cambiado.escuchar && cambiado.escuchar_por == muda.info.id && cambiado.exclusivo != antes.exclusivo);
    }

    /// Solo lee: muestra el estado de todos los dispositivos.
    #[test]
    #[ignore]
    fn ver_estado() {
        let en: IMMDeviceEnumerator = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap()
        };
        for a in enumerar(&en, &Politica::nueva().unwrap(), Vec::new()).unwrap() {
            println!("{:#?}", a.info);
        }
    }
}
