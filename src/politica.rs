//! Ajustes de los dispositivos de audio que Windows no expone con una API pública.
//! `IPolicyConfig` es la interfaz interna que usa el propio panel de sonido: aquí se
//! llama por posición en su tabla de métodos.

use core::ffi::c_void;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::core::{BOOL, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Result as WR};

const CLASE: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
const INTERFAZ: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

const LEER_FORMATO: usize = 4;
const PONER_FORMATO: usize = 6;
const LEER_PROPIEDAD: usize = 11;
const PONER_PROPIEDAD: usize = 12;
const PREDETERMINADO: usize = 13;

/// Propiedad del dispositivo y si vive en el almacén de efectos.
#[derive(Clone, Copy)]
pub struct Clave(PROPERTYKEY, bool);

const fn k(g: u128, pid: u32, efectos: bool) -> Clave {
    Clave(PROPERTYKEY { fmtid: GUID::from_u128(g), pid }, efectos)
}

const ESCUCHA: u128 = 0x24dbb0fc_9311_4b3d_9cf0_18ff155639d4;
const EXTREMO: u128 = 0xb3f8fa53_0004_438e_9003_51a46e139bfc;
pub const ESCUCHAR_POR: Clave = k(ESCUCHA, 0, false);
pub const ESCUCHAR: Clave = k(ESCUCHA, 1, false);
pub const EXCLUSIVO: Clave = k(EXTREMO, 3, false);
pub const PRIORIDAD: Clave = k(EXTREMO, 4, false);
/// 1 = todas las mejoras apagadas.
pub const SIN_MEJORAS: Clave = k(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e, 5, true);
/// Igualación de volumen de los efectos de Microsoft.
pub const SONORIDAD: Clave = k(0xe0a941a0_88a2_4df5_8d6b_dd20bb06e8fb, 4, true);
/// Identifica qué efecto está instalado.
const EFECTO: Clave = k(0xd04e05a6_594b_4fb6_a80d_01af5eed7d1d, 3, true);
const EFECTO_MICROSOFT: &str = "{5860E1C5-F95C-4A7A-8EC8-8AEF24F379A1}";
const PAQUETE_EFECTOS: Clave = k(0x9e6136e0_57ab_4949_b57a_3627be142855, 100, true);

/// Misma forma que PROPVARIANT en 64 bits, para no pelear con sus uniones.
#[repr(C)]
#[derive(Default)]
struct Variante {
    tipo: u16,
    _r: [u16; 3],
    valor: u64,
    _r2: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Nada,
    Si(bool),
    Numero(u32),
    Texto(String),
}

pub struct Politica {
    base: IUnknown,
}

impl Politica {
    pub fn nueva() -> WR<Self> {
        unsafe {
            let u: IUnknown = CoCreateInstance(&CLASE, None, CLSCTX_ALL)?;
            let mut p = std::ptr::null_mut();
            u.query(&INTERFAZ, &mut p).ok()?;
            Ok(Self { base: IUnknown::from_raw(p) })
        }
    }

    /// # Safety
    /// `F` debe ser la firma exacta del método en esa posición.
    unsafe fn metodo<F: Copy>(&self, i: usize) -> F {
        const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
        unsafe {
            let tabla = *(self.base.as_raw() as *const *const *const c_void);
            std::mem::transmute_copy(&*tabla.add(i))
        }
    }

    pub fn predeterminado(&self, id: &str, roles: &[ERole]) -> WR<()> {
        type F = unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
        let id = HSTRING::from(id);
        let f: F = unsafe { self.metodo(PREDETERMINADO) };
        roles.iter().try_for_each(|r| unsafe { f(self.base.as_raw(), PCWSTR(id.as_ptr()), *r) }.ok())
    }

    pub fn leer(&self, id: &str, c: Clave) -> Valor {
        type F = unsafe extern "system" fn(*mut c_void, PCWSTR, BOOL, *const PROPERTYKEY, *mut Variante) -> HRESULT;
        const { assert!(size_of::<Variante>() == size_of::<PROPVARIANT>()) };
        let id = HSTRING::from(id);
        let mut v = Variante::default();
        unsafe {
            let f: F = self.metodo(LEER_PROPIEDAD);
            if f(self.base.as_raw(), PCWSTR(id.as_ptr()), c.1.into(), &c.0, &mut v).is_err() {
                return Valor::Nada;
            }
            let r = match v.tipo {
                11 => Valor::Si(v.valor as u16 != 0),
                19 => Valor::Numero(v.valor as u32),
                31 if v.valor != 0 => Valor::Texto(PWSTR(v.valor as *mut u16).to_string().unwrap_or_default()),
                _ => Valor::Nada,
            };
            let _ = PropVariantClear(&mut v as *mut _ as *mut PROPVARIANT);
            r
        }
    }

    pub fn poner(&self, id: &str, c: Clave, valor: &Valor) -> WR<()> {
        type F = unsafe extern "system" fn(*mut c_void, PCWSTR, BOOL, *const PROPERTYKEY, *const Variante) -> HRESULT;
        let id = HSTRING::from(id);
        // Debe vivir hasta después de la llamada: la variante solo guarda el puntero.
        let texto = if let Valor::Texto(t) = valor { HSTRING::from(t) } else { HSTRING::new() };
        let (tipo, valor) = match valor {
            Valor::Nada => (0, 0),
            Valor::Si(s) => (11, if *s { 0xFFFF } else { 0 }),
            Valor::Numero(n) => (19, *n as u64),
            Valor::Texto(_) => (31, texto.as_ptr() as u64),
        };
        let v = Variante { tipo, valor, ..Default::default() };
        unsafe {
            let f: F = self.metodo(PONER_PROPIEDAD);
            f(self.base.as_raw(), PCWSTR(id.as_ptr()), c.1.into(), &c.0, &v).ok()
        }
    }

    fn formato(&self, id: &str) -> WR<WAVEFORMATEXTENSIBLE> {
        type F = unsafe extern "system" fn(*mut c_void, PCWSTR, BOOL, *mut *mut WAVEFORMATEX) -> HRESULT;
        let id = HSTRING::from(id);
        unsafe {
            let f: F = self.metodo(LEER_FORMATO);
            let mut p = std::ptr::null_mut();
            f(self.base.as_raw(), PCWSTR(id.as_ptr()), false.into(), &mut p).ok()?;
            let base = std::ptr::read_unaligned(p);
            let r = if base.cbSize >= 22 {
                std::ptr::read_unaligned(p as *const WAVEFORMATEXTENSIBLE)
            } else {
                // Los formatos simples se completan: 1 canal = centro, 2 = izquierda y derecha.
                let mascara = if base.nChannels == 1 { 4 } else { (1u32 << base.nChannels.min(18)) - 1 };
                armar(base.nChannels, mascara, base.wBitsPerSample, base.nSamplesPerSec, false)
            };
            CoTaskMemFree(Some(p as _));
            Ok(r)
        }
    }

    /// (bits, Hz) actual y los que admite el dispositivo.
    pub fn formatos(&self, id: &str, d: &IMMDevice) -> WR<((u16, u32), Vec<(u16, u32)>)> {
        let a = self.formato(id)?;
        let actual = bits_hz(&a);
        let c: IAudioClient = unsafe { d.Activate(CLSCTX_ALL, None)? };
        let mut r = Vec::new();
        for hz in [16_000, 44_100, 48_000, 88_200, 96_000, 192_000] {
            for bits in [16, 24, 32] {
                let f = armar(a.Format.nChannels, a.dwChannelMask, bits, hz, false);
                let si = unsafe { c.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, &f.Format, None) }.0 == 0;
                if si || actual == (bits, hz) {
                    r.push((bits, hz));
                }
            }
        }
        if !r.contains(&actual) {
            r.push(actual);
        }
        Ok((actual, r))
    }

    pub fn formato_actual(&self, id: &str) -> WR<(u16, u32)> {
        self.formato(id).map(|f| bits_hz(&f))
    }

    pub fn poner_formato(&self, id: &str, (bits, hz): (u16, u32)) -> WR<()> {
        type F = unsafe extern "system" fn(*mut c_void, PCWSTR, *const WAVEFORMATEXTENSIBLE, *const WAVEFORMATEXTENSIBLE) -> HRESULT;
        let a = self.formato(id)?;
        let (canales, mascara) = (a.Format.nChannels, a.dwChannelMask);
        let equipo = armar(canales, mascara, bits, hz, false);
        // Windows mezcla siempre en coma flotante de 32 bits.
        let mezcla = armar(canales, mascara, 32, hz, true);
        let id = HSTRING::from(id);
        unsafe {
            let f: F = self.metodo(PONER_FORMATO);
            f(self.base.as_raw(), PCWSTR(id.as_ptr()), &equipo, &mezcla).ok()
        }
    }

    /// `None` si el dispositivo no tiene efectos instalados.
    pub fn mejoras(&self, id: &str) -> Option<bool> {
        let hay = [EFECTO, PAQUETE_EFECTOS].iter().any(|c| self.leer(id, *c) != Valor::Nada);
        hay.then(|| self.leer(id, SIN_MEJORAS) != Valor::Numero(1))
    }

    pub fn sonoridad(&self, id: &str) -> Option<bool> {
        match self.leer(id, EFECTO) {
            Valor::Texto(t) if t.eq_ignore_ascii_case(EFECTO_MICROSOFT) => Some(self.leer(id, SONORIDAD) == Valor::Si(true)),
            _ => None,
        }
    }

    /// Las opciones de uso exclusivo vienen activadas si nunca se tocaron.
    pub fn exclusivo(&self, id: &str, c: Clave) -> bool {
        self.leer(id, c) != Valor::Numero(0)
    }
}

fn bits_hz(f: &WAVEFORMATEXTENSIBLE) -> (u16, u32) {
    let validos = unsafe { f.Samples.wValidBitsPerSample };
    (if validos == 0 { f.Format.wBitsPerSample } else { validos }, f.Format.nSamplesPerSec)
}

fn armar(canales: u16, mascara: u32, bits: u16, hz: u32, flotante: bool) -> WAVEFORMATEXTENSIBLE {
    let bloque = canales * bits / 8;
    // KSDATAFORMAT_SUBTYPE_PCM o _IEEE_FLOAT: solo cambia el primer campo.
    let tipo = if flotante { 3 } else { 1 };
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: 0xFFFE,
            nChannels: canales,
            nSamplesPerSec: hz,
            nAvgBytesPerSec: hz * bloque as u32,
            nBlockAlign: bloque,
            wBitsPerSample: bits,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: bits },
        dwChannelMask: mascara,
        SubFormat: GUID::from_values(tipo, 0, 0x10, [0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71]),
    }
}

/// Control automático de ganancia del micrófono, si su hardware lo tiene.
pub fn buscar_agc(d: &IMMDevice) -> Option<IAudioAutoGainControl> {
    unsafe {
        let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None).ok()?;
        let inicio: IPart = t.GetConnector(0).ok()?.GetConnectedTo().ok()?.cast().ok()?;
        let mut cola = vec![inicio];
        // El límite evita vueltas infinitas si el controlador describe un ciclo.
        for _ in 0..32 {
            let p = cola.pop()?;
            let mut r = std::ptr::null_mut();
            if p.Activate(CLSCTX_ALL.0, &IAudioAutoGainControl::IID, Some(&mut r)).is_ok() && !r.is_null() {
                return Some(IAudioAutoGainControl::from_raw(r));
            }
            if let Ok(l) = p.EnumPartsIncoming() {
                cola.extend((0..l.GetCount().unwrap_or(0)).filter_map(|i| l.GetPart(i).ok()));
            }
        }
        None
    }
}
