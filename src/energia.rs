//! Planes de energía de Windows: elegir el activo y ajustar lo principal.

use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree, WIN32_ERROR};
use windows::Win32::System::Power::*;
use windows::core::GUID;

pub struct Ajuste {
    pub nombre: &'static str,
    /// Segundos (0 = nunca) o porcentaje.
    pub es_tiempo: bool,
    grupo: GUID,
    clave: GUID,
}

const fn a(nombre: &'static str, es_tiempo: bool, grupo: u128, clave: u128) -> Ajuste {
    Ajuste { nombre, es_tiempo, grupo: GUID::from_u128(grupo), clave: GUID::from_u128(clave) }
}

const CPU: u128 = 0x54533251_82be_4824_96c1_47b60b740d00;
pub const CPU_MIN: usize = 3;
pub const CPU_MAX: usize = 4;
pub const AJUSTES: [Ajuste; 5] = [
    a("Apagar la pantalla", true, 0x7516b95f_f776_4464_8c53_06167f40cc99, 0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e),
    a("Suspender el equipo", true, 0x238c9fa8_0aad_41ed_83f4_97be242c8f20, 0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da),
    a("Apagar los discos duros", true, 0x0012ee47_9041_4b5d_9b77_535fba8b1442, 0x6738e2c4_e8a5_4a42_b16a_e040e769756e),
    a("Procesador: mínimo", false, CPU, 0x893dee8e_2bef_41e0_89c6_b55d0929964c),
    a("Procesador: máximo", false, CPU, 0xbc5038f7_23e0_4960_96da_33abaf5935ec),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub id: GUID,
    pub nombre: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Energia {
    pub planes: Vec<Plan>,
    pub activo: Option<GUID>,
    /// Valores del plan activo; `None` si el equipo no ofrece ese ajuste.
    pub valores: [Option<u32>; AJUSTES.len()],
    /// Los planes guardan valores aparte para enchufado y con batería: se usan los de ahora.
    pub con_bateria: bool,
}

fn ok(e: WIN32_ERROR) -> Result<(), String> {
    e.ok().map_err(|e| e.message())
}

fn activo() -> Option<GUID> {
    unsafe {
        let mut p = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut p) != ERROR_SUCCESS || p.is_null() {
            return None;
        }
        let g = *p;
        LocalFree(Some(HLOCAL(p as _)));
        Some(g)
    }
}

fn nombre(id: &GUID) -> String {
    unsafe {
        // Con u16 el búfer queda alineado para leer UTF-16.
        let mut b = [0u16; 256];
        let mut n = size_of_val(&b) as u32;
        if PowerReadFriendlyName(None, Some(id), None, None, Some(b.as_mut_ptr() as _), &mut n) != ERROR_SUCCESS {
            return "Plan sin nombre".into();
        }
        String::from_utf16_lossy(&b).trim_end_matches('\0').to_string()
    }
}

impl Energia {
    pub fn leer() -> Self {
        let mut planes = Vec::new();
        for i in 0.. {
            let mut id = GUID::zeroed();
            let mut n = size_of::<GUID>() as u32;
            let r = unsafe { PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut id as *mut _ as _), &mut n) };
            if r != ERROR_SUCCESS {
                break;
            }
            planes.push(Plan { id, nombre: nombre(&id) });
        }
        let mut s = SYSTEM_POWER_STATUS::default();
        let con_bateria = unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0;
        let activo = activo();
        let valores = std::array::from_fn(|i| {
            let (id, k, mut v) = (activo?, &AJUSTES[i], 0);
            let bien = unsafe {
                if con_bateria {
                    PowerReadDCValueIndex(None, Some(&id), Some(&k.grupo), Some(&k.clave), &mut v) == 0
                } else {
                    PowerReadACValueIndex(None, Some(&id), Some(&k.grupo), Some(&k.clave), &mut v) == ERROR_SUCCESS
                }
            };
            bien.then_some(v)
        });
        Self { planes, activo, valores, con_bateria }
    }

    pub fn nombre_activo(&self) -> &str {
        self.planes.iter().find(|p| Some(p.id) == self.activo).map_or("sin plan", |p| &p.nombre)
    }

    pub fn activar(id: &GUID) -> Result<(), String> {
        ok(unsafe { PowerSetActiveScheme(None, Some(id)) })
    }

    pub fn poner(&self, ajuste: usize, v: u32) -> Result<(), String> {
        let id = self.activo.ok_or("Windows no informa el plan activo")?;
        let k = &AJUSTES[ajuste];
        ok(unsafe {
            if self.con_bateria {
                WIN32_ERROR(PowerWriteDCValueIndex(None, &id, Some(&k.grupo), Some(&k.clave), v))
            } else {
                PowerWriteACValueIndex(None, &id, Some(&k.grupo), Some(&k.clave), v)
            }
        })?;
        // Lo escrito no rige hasta volver a activar el plan.
        Self::activar(&id)
    }
}

pub fn tiempo(s: u32) -> String {
    match s {
        0 => "Nunca".into(),
        s if s < 60 => format!("{s} s"),
        s if s % 3600 == 0 => format!("{} h", s / 3600),
        s if s > 3600 => format!("{} h {} min", s / 3600, s % 3600 / 60),
        s => format!("{} min", s / 60),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn textos_de_tiempo() {
        let t = [0, 30, 60, 900, 3600, 5400, 18000].map(tiempo);
        assert_eq!(t, ["Nunca", "30 s", "1 min", "15 min", "1 h", "1 h 30 min", "5 h"]);
    }

    /// Reescribe los mismos valores en el plan activo: nada cambia.
    #[test]
    #[ignore]
    fn planes_reales() {
        let e = Energia::leer();
        println!("{e:#?}");
        assert!(!e.planes.is_empty() && e.activo.is_some());
        for (i, v) in e.valores.iter().enumerate() {
            if let Some(v) = v {
                e.poner(i, *v).unwrap();
            }
        }
        assert_eq!(e, Energia::leer());
    }
}
