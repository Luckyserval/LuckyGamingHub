//! Ecualizador: preajustes de fábrica, archivos .astroeq y cálculo de la curva.

use crate::a50::*;

type Fila = (&'static str, [i32; 5], [u16; 5], [f32; 5]);
const FABRICA: [Fila; 5] = [
    ("A50 MOD KIT", [-5, -7, 5, -7, 5], [200, 325, 2753, 6691, 11002], [0.0, 1.7, 2.0, 0.5, 0.0]),
    ("ASTRO", [6, -5, 0, 7, 7], [90, 406, 783, 4001, 7001], [0.0, 2.0, 2.0, 2.0, 0.0]),
    ("MEDIA", [0, -3, 0, 2, 4], [95, 406, 783, 3901, 6339], [0.0, 2.0, 2.0, 1.7, 0.0]),
    ("PRO", [5, -2, 1, 7, 1], [95, 406, 783, 3901, 6339], [0.0, 2.0, 2.0, 0.5, 0.0]),
    ("STUDIO", [0, 0, 0, 5, 7], [95, 419, 783, 3499, 6100], [0.0, 1.0, 2.0, 1.0, 0.0]),
];

pub fn fabrica() -> Vec<Preset> {
    FABRICA
        .iter()
        .map(|(n, g, f, w)| Preset {
            nombre: n.to_string(),
            bandas: std::array::from_fn(|i| Banda { ganancia: g[i], frecuencia: f[i], ancho: w[i] }),
        })
        .collect()
}

pub fn a_texto(p: &Preset) -> String {
    let mut s = format!("[General]\nName={}\n\n[Eq_Bands]\n", p.nombre.replace(['\r', '\n'], " "));
    for (i, b) in p.bandas.iter().enumerate() {
        s += &format!("Eq_Band_{}={}\n", i + 1, b.ganancia);
    }
    for (i, b) in p.bandas.iter().enumerate() {
        s += &format!("Eq_Freq_Band_{}={}\n", i + 1, b.frecuencia);
    }
    for i in 1..4 {
        s += &format!("Eq_Bandwidth_{}={}\n", i + 1, (p.bandas[i].ancho * 100.0).round() / 100.0);
    }
    s
}

pub fn de_texto(t: &str) -> Result<Preset, String> {
    let campo = |k: &str| {
        t.trim_start_matches('\u{feff}')
            .lines()
            .filter_map(|l| l.split_once('='))
            .find(|(a, _)| a.trim() == k)
            .map(|(_, v)| v.trim())
    };
    // Command Center escribe los decimales con coma si Windows está en español.
    let num = |k: String| -> Result<f32, String> {
        campo(&k)
            .and_then(|v| v.replace(',', ".").parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .ok_or(format!("Al archivo le falta un valor válido en {k}"))
    };
    let mut bandas = [Banda { ganancia: 0, frecuencia: 1000, ancho: 0.0 }; 5];
    for (i, b) in bandas.iter_mut().enumerate() {
        b.ganancia = (num(format!("Eq_Band_{}", i + 1))?.round() as i32).clamp(-GANANCIA_MAX, GANANCIA_MAX);
        b.frecuencia = (num(format!("Eq_Freq_Band_{}", i + 1))?.round() as u16).clamp(FREC_MIN, FREC_MAX);
        if (1..4).contains(&i) {
            b.ancho = num(format!("Eq_Bandwidth_{}", i + 1))?.clamp(ANCHO_MIN, ANCHO_MAX);
        }
    }
    let nombre = campo("Name").filter(|n| !n.is_empty()).unwrap_or("Importado");
    Ok(Preset { nombre: recortar(nombre).to_string(), bandas })
}

/// Respuesta aproximada en dB (filtros RBJ a 48 kHz). El filtro exacto de los A50 no es público.
pub fn respuesta_db(bandas: &[Banda; 5], hz: f32) -> f32 {
    use std::f32::consts::{LN_2, PI, SQRT_2};
    let w = 2.0 * PI * hz / 48_000.0;
    bandas
        .iter()
        .enumerate()
        .filter(|(_, b)| b.ganancia != 0)
        .map(|(i, b)| {
            let a = 10f32.powf(b.ganancia as f32 / 40.0);
            let w0 = 2.0 * PI * b.frecuencia as f32 / 48_000.0;
            let (s, c) = w0.sin_cos();
            let (n, d) = if (1..4).contains(&i) {
                let al = s * (LN_2 / 2.0 * b.ancho.max(0.05) * w0 / s).sinh();
                ([1.0 + al * a, -2.0 * c, 1.0 - al * a], [1.0 + al / a, -2.0 * c, 1.0 - al / a])
            } else {
                // Graves y agudos son repisas simétricas: solo cambia el signo del coseno.
                let z = if i == 0 { 1.0 } else { -1.0 };
                let r = a.sqrt() * s * SQRT_2;
                let (m, e) = (a + 1.0, (a - 1.0) * c * z);
                (
                    [a * (m - e + r), z * 2.0 * a * ((a - 1.0) - m * c * z), a * (m - e - r)],
                    [m + e + r, z * -2.0 * ((a - 1.0) + m * c * z), m + e - r],
                )
            };
            let mag = |k: [f32; 3]| {
                let re = k[0] + k[1] * w.cos() + k[2] * (2.0 * w).cos();
                let im = k[1] * w.sin() + k[2] * (2.0 * w).sin();
                re * re + im * im
            };
            10.0 * (mag(n) / mag(d)).max(1e-9).log10()
        })
        .sum()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_del_archivo() {
        for p in fabrica() {
            assert_eq!(de_texto(&a_texto(&p)).unwrap(), p);
        }
    }

    #[test]
    fn acepta_coma_decimal_y_rechaza_basura() {
        let t = a_texto(&fabrica()[0]).replace("Eq_Bandwidth_4=", "Eq_Bandwidth_4=0,5\nx=");
        assert_eq!(de_texto(&format!("\u{feff}{t}")).unwrap().bandas[3].ancho, 0.5);
        assert!(de_texto("hola").is_err());
    }

    #[test]
    fn la_curva_alcanza_la_ganancia_de_cada_filtro() {
        let mut b = fabrica()[0].bandas.map(|b| Banda { ganancia: 0, ..b });
        assert_eq!(respuesta_db(&b, 1000.0), 0.0);
        b[2] = Banda { ganancia: 6, frecuencia: 1000, ancho: 1.0 };
        assert!((respuesta_db(&b, 1000.0) - 6.0).abs() < 0.05);
        b[2].ganancia = 0;
        b[0] = Banda { ganancia: 7, frecuencia: 200, ancho: 0.0 };
        assert!((respuesta_db(&b, 20.0) - 7.0).abs() < 0.3 && respuesta_db(&b, 8000.0).abs() < 0.3);
        b[0].ganancia = 0;
        b[4] = Banda { ganancia: -5, frecuencia: 4000, ancho: 0.0 };
        assert!((respuesta_db(&b, 20_000.0) + 5.0).abs() < 0.3 && respuesta_db(&b, 100.0).abs() < 0.3);
    }
}
