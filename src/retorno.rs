//! Retorno del micrófono: muchos auriculares USB mezclan ellos mismos el micrófono en la salida, y Windows lo
//! muestra como otra barra en «Niveles». Se busca en el recorrido del sonido que describe el controlador.

use std::collections::HashMap;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{Interface, Result as WR};

/// Lo que se muestra. Cada parte falta si el aparato no la tiene.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Retorno {
    pub silencio: Option<bool>,
    /// 0 a 1.
    pub volumen: Option<f32>,
}

#[derive(Default)]
pub struct Controles {
    silencio: Vec<IAudioMute>,
    volumen: Vec<IAudioVolumeLevel>,
}

/// Una pieza del recorrido, desde la salida hacia atrás.
#[derive(Clone, Debug, Default)]
struct Pieza {
    entradas: Vec<usize>,
    /// Alimenta a más de una pieza, o no se pudo saber.
    reparte: bool,
    microfono: bool,
}

/// Las piezas por las que solo pasa el micrófono camino a la salida `0`. Quedan fuera las que comparte con lo que
/// suena (bajarían todo) y con la grabación (los demás dejarían de escuchar).
fn propias(l: &[Pieza]) -> Vec<usize> {
    fn solo_micro(l: &[Pieza], i: usize, pasos: usize) -> bool {
        let p = &l[i];
        pasos > 0 && if p.entradas.is_empty() { p.microfono } else { p.entradas.iter().all(|&e| solo_micro(l, e, pasos - 1)) }
    }
    let (mut r, mut cola, mut vistas) = (Vec::new(), vec![0], vec![false; l.len()]);
    while let Some(i) = cola.pop() {
        // Más atrás de una pieza que reparte, todo llega también a la grabación.
        if std::mem::replace(&mut vistas[i], true) || l[i].reparte {
            continue;
        }
        if i != 0 && !l[i].entradas.is_empty() && solo_micro(l, i, 16) {
            r.push(i);
        }
        cola.extend(&l[i].entradas);
    }
    r.sort();
    r
}

unsafe fn recorrer(inicio: IPart) -> WR<(Vec<Pieza>, Vec<IPart>)> {
    unsafe {
        let mut puestos = HashMap::from([(inicio.GetLocalId()?, 0)]);
        let (mut piezas, mut partes) = (Vec::new(), vec![inicio]);
        // El límite cuida de un controlador que describa algo enorme: sin el recorrido completo no se toca nada.
        while piezas.len() < partes.len() {
            if partes.len() > 128 {
                return Err(ERROR_NOT_FOUND.into());
            }
            let p = partes[piezas.len()].clone();
            let mut pieza = Pieza {
                reparte: match p.EnumPartsOutgoing() {
                    Ok(l) => l.GetCount()? > 1,
                    Err(e) => e.code() != ERROR_NOT_FOUND.to_hresult(),
                },
                // KSNODETYPE_MICROPHONE y parientes, y los de auriculares con micrófono.
                microfono: matches!(p.GetSubType()?.data1, 0xDFF2_1BE0..=0xDFF2_1BE6 | 0xDFF2_1DE0..=0xDFF2_1DE5),
                ..Default::default()
            };
            match p.EnumPartsIncoming() {
                Ok(l) => {
                    for i in 0..l.GetCount()? {
                        let q = l.GetPart(i)?;
                        let k = *puestos.entry(q.GetLocalId()?).or_insert_with(|| {
                            partes.push(q);
                            partes.len() - 1
                        });
                        pieza.entradas.push(k);
                    }
                }
                Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => {}
                Err(e) => return Err(e),
            }
            piezas.push(pieza);
        }
        Ok((piezas, partes))
    }
}

unsafe fn activar<T: Interface>(p: &IPart) -> Option<T> {
    unsafe {
        let mut r = std::ptr::null_mut();
        p.Activate(CLSCTX_ALL.0, &T::IID, Some(&mut r)).ok()?;
        (!r.is_null()).then(|| T::from_raw(r))
    }
}

/// Decibelios a 0–1. Lo que está 48 dB bajo el máximo ya no se oye: ahí empieza la barra.
fn a_barra(db: f32, min: f32, max: f32) -> f32 {
    let piso = min.max(max - 48.0);
    ((db - piso) / (max - piso)).clamp(0.0, 1.0)
}

fn a_db(v: f32, min: f32, max: f32) -> f32 {
    let piso = min.max(max - 48.0);
    if v <= 0.0 { min } else { piso + v.min(1.0) * (max - piso) }
}

unsafe fn rango(v: &IAudioVolumeLevel) -> WR<(f32, f32)> {
    unsafe {
        let (mut min, mut max, mut paso) = (0.0, 0.0, 0.0);
        v.GetLevelRange(0, &mut min, &mut max, &mut paso)?;
        Ok((min, max))
    }
}

impl Controles {
    pub fn buscar(d: &IMMDevice) -> Option<Self> {
        unsafe {
            let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None).ok()?;
            let inicio: IPart = t.GetConnector(0).ok()?.GetConnectedTo().ok()?.cast().ok()?;
            let (piezas, partes) = recorrer(inicio).ok()?;
            Self::de(propias(&piezas).into_iter().map(|i| &partes[i]))
        }
    }

    unsafe fn de<'a>(l: impl Iterator<Item = &'a IPart>) -> Option<Self> {
        let mut r = Self::default();
        for p in l {
            unsafe {
                r.silencio.extend(activar::<IAudioMute>(p));
                r.volumen.extend(activar::<IAudioVolumeLevel>(p).filter(|v| rango(v).is_ok_and(|(a, b)| b > a)));
            }
        }
        (!r.silencio.is_empty() || !r.volumen.is_empty()).then_some(r)
    }

    pub fn leer(&self) -> Retorno {
        unsafe {
            Retorno {
                // Con varios seguidos, alcanza con uno para que no se oiga.
                silencio: self.silencio.iter().filter_map(|m| m.GetMute().ok()).map(|b| b.as_bool()).reduce(|a, b| a || b),
                volumen: self.volumen.first().and_then(|v| {
                    let (min, max) = rango(v).ok()?;
                    let mayor = (0..v.GetChannelCount().ok()?).filter_map(|c| v.GetLevel(c).ok()).reduce(f32::max)?;
                    Some(a_barra(mayor, min, max))
                }),
            }
        }
    }

    pub fn silenciar(&self, s: bool) -> WR<()> {
        // Para que se oiga tienen que estar todos abiertos; para callarlo, basta el primero, pero se callan todos.
        self.silencio.iter().try_for_each(|m| unsafe { m.SetMute(s, None) })
    }

    pub fn poner(&self, x: f32) -> WR<()> {
        let Some(v) = self.volumen.first() else { return Ok(()) };
        unsafe {
            let (min, max) = rango(v)?;
            v.SetLevelUniform(a_db(x, min, max), None)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(entradas: &[usize]) -> Pieza {
        Pieza { entradas: entradas.to_vec(), ..Default::default() }
    }

    fn mic() -> Pieza {
        Pieza { microfono: true, ..Default::default() }
    }

    fn reparte(p: Pieza) -> Pieza {
        Pieza { reparte: true, ..p }
    }

    #[test]
    fn auricular_usb() {
        // 0 salida ← 1 silencio general ← 2 volumen general ← 3 mezcla ← (4 lo que suena, 5 silencio ← 6 volumen ← 7 micrófono)
        let l = [p(&[1]), p(&[2]), p(&[3]), p(&[4, 5]), p(&[]), p(&[6]), p(&[7]), reparte(mic())];
        assert_eq!(propias(&l), [5, 6]);
        // Con el volumen general antes de la mezcla.
        assert_eq!(propias(&[p(&[1]), p(&[2, 4]), p(&[3]), p(&[]), p(&[5]), mic()]), [4]);
    }

    #[test]
    fn no_toca_lo_compartido() {
        // El volumen 4 alimenta también a la grabación, y con él todo lo que está antes.
        let l = [p(&[1]), p(&[2, 3]), p(&[]), p(&[4]), reparte(p(&[5])), p(&[6]), mic()];
        assert_eq!(propias(&l), [3]);
        // Sin micrófono, o con otra entrada mezclada, no hay nada propio.
        assert!(propias(&[p(&[1]), p(&[2]), p(&[])]).is_empty());
        assert!(propias(&[p(&[1]), p(&[2, 3]), mic(), p(&[])]).is_empty());
        // Un ciclo no cuelga.
        assert!(propias(&[p(&[1]), p(&[2]), p(&[1])]).is_empty());
    }

    #[test]
    fn barra_y_decibelios() {
        for (min, max) in [(-23.0, 6.0), (-128.0, 0.0), (0.0, 30.0)] {
            assert_eq!((a_db(0.0, min, max), a_db(1.0, min, max), a_barra(min, min, max)), (min, max, 0.0));
            for v in [0.1, 0.5, 0.9] {
                assert!((a_barra(a_db(v, min, max), min, max) - v).abs() < 1e-4);
            }
        }
    }

    /// Los controles de verdad, con los de la salida muda de Voicemod, y los repone.
    #[test]
    #[ignore]
    fn controles_reales() {
        use windows::Win32::System::Com::*;
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let l = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).unwrap();
            let mut hecho = false;
            for i in 0..l.GetCount().unwrap() {
                let d = l.Item(i).unwrap();
                let n = d.OpenPropertyStore(STGM_READ).unwrap().GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName).unwrap().to_string();
                println!("{n}: {:?}", Controles::buscar(&d).map(|c| c.leer()));
                if !n.contains("Dummy Output") {
                    continue;
                }
                let t: IDeviceTopology = d.Activate(CLSCTX_ALL, None).unwrap();
                let (_, partes) = recorrer(t.GetConnector(0).unwrap().GetConnectedTo().unwrap().cast().unwrap()).unwrap();
                let c = Controles::de(partes.iter()).unwrap();
                let antes = c.leer();
                let db: Vec<f32> = (0..c.volumen[0].GetChannelCount().unwrap()).map(|k| c.volumen[0].GetLevel(k).unwrap()).collect();
                let r = (c.silenciar(!antes.silencio.unwrap()), c.poner(0.5), c.leer());
                c.silenciar(antes.silencio.unwrap()).unwrap();
                db.iter().enumerate().for_each(|(k, v)| c.volumen[0].SetLevel(k as u32, *v, None).unwrap());
                println!("antes {antes:?}, cambiado {r:?}, después {:?}", c.leer());
                assert!(r.0.is_ok() && r.1.is_ok() && r.2.silencio != antes.silencio && (r.2.volumen.unwrap() - 0.5).abs() < 0.05);
                let fin = c.leer();
                assert!(fin.silencio == antes.silencio && (fin.volumen.unwrap() - antes.volumen.unwrap()).abs() < 0.01);
                hecho = true;
            }
            assert!(hecho, "sin salida muda");
        }
    }
}
