//! Qué dice cada mensaje de una tableta, según su familia.
//!
//! Los formatos son los que documenta OpenTabletDriver (https://opentabletdriver.net), con
//! licencia LGPL-3.0; este archivo y `assets/tabletas.json` derivan de ese proyecto y llevan la
//! misma licencia.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lapiz {
    pub x: u32,
    pub y: u32,
    pub presion: u32,
    /// Un bit por botón.
    pub botones: u8,
    pub borrador: bool,
    /// Grados hacia la derecha y hacia el usuario.
    pub inclinacion: (i8, i8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Informe {
    pub lapiz: Option<Lapiz>,
    /// El lápiz se alejó.
    pub fuera: bool,
    /// Teclas de la tableta, un bit por cada una.
    pub teclas: Option<u32>,
    /// Pasos de cada rueda.
    pub pasos: [i32; 2],
    /// Lugar del dedo en el anillo táctil; `Some(None)` es que lo soltó.
    pub anillo: Option<Option<u8>>,
}

/// Lo que algunas familias necesitan recordar entre mensajes.
#[derive(Default)]
pub struct Memoria {
    lapiz: Lapiz,
    rueda: u8,
    teclas: u32,
    borrador: bool,
    cerca: bool,
}

/// Lee sin pasarse: lo que falta vale cero.
struct M<'a>(&'a [u8]);

impl M<'_> {
    fn b(&self, i: usize) -> u8 {
        self.0.get(i).copied().unwrap_or(0)
    }
    fn n(&self, i: usize) -> u32 {
        self.b(i) as u32
    }
    fn bit(&self, i: usize, b: u8) -> bool {
        self.b(i) >> b & 1 != 0
    }
    fn u16(&self, i: usize) -> u32 {
        self.n(i) | self.n(i + 1) << 8
    }
    fn i16(&self, i: usize) -> i32 {
        self.u16(i) as i16 as i32
    }
    fn grados(&self, i: usize) -> i8 {
        self.b(i) as i8
    }
    /// Varios bytes seguidos como una sola fila de teclas.
    fn fila(&self, i: usize, bits: u32) -> u32 {
        (self.n(i) | self.n(i + 1) << 8 | self.n(i + 2) << 16) & ((1u64 << bits) - 1) as u32
    }
    /// Los bits elegidos de un byte, en ese orden.
    fn estos(&self, i: usize, l: &[u8]) -> u8 {
        l.iter().enumerate().fold(0, |r, (k, b)| r | (self.bit(i, *b) as u8) << k)
    }
    /// El formato más común: botones, X, Y y presión de corrido.
    fn comun(&self, i: usize) -> Lapiz {
        Lapiz { x: self.u16(i + 2), y: self.u16(i + 4), presion: self.u16(i + 6), botones: self.estos(i + 1, &[1, 2, 3]), ..Default::default() }
    }
}

fn lapiz(l: Lapiz) -> Informe {
    Informe { lapiz: Some(l), ..Default::default() }
}

fn teclas(t: u32) -> Informe {
    Informe { teclas: Some(t), ..Default::default() }
}

const FUERA: Informe = Informe { lapiz: None, fuera: true, teclas: None, pasos: [0; 2], anillo: None };
const NADA: Informe = Informe { lapiz: None, fuera: false, teclas: None, pasos: [0; 2], anillo: None };

fn invertido(v: i8) -> i8 {
    v.saturating_neg()
}

fn anillo(b: u8) -> Option<Option<u8>> {
    Some((b & 0x80 != 0).then_some(b & 0x7F))
}

/// Rueda que manda 1 o 2 según el sentido.
fn sentido(b: u8) -> i32 {
    match b {
        1 => 1,
        2 => -1,
        _ => 0,
    }
}

fn uclogic(m: &M) -> Informe {
    teclas(m.fila(4, 20))
}

fn xp_teclas(m: &M, i: usize) -> Informe {
    let paso = |a, b| if m.bit(7, a) { 1 } else if m.bit(7, b) { -1 } else { 0 };
    Informe { teclas: Some(m.fila(i, 20)), pasos: [paso(0, 1), paso(4, 5)], ..Default::default() }
}

/// `mascara` deja solo los bits que son presión: el resto va aparte en algunos modelos.
fn xp_lapiz(m: &M, mascara: u32) -> Informe {
    let mut l = Lapiz { presion: m.u16(6) & mascara, botones: m.estos(1, &[1, 2]), borrador: m.bit(1, 3), ..m.comun(0) };
    if m.0.len() >= 10 {
        l.inclinacion = (m.grados(8), m.grados(9));
    } else {
        // Los más simples no tienen borrador: ese bit es un tercer botón.
        (l.botones, l.borrador) = (m.estos(1, &[1, 2, 3]), false);
    }
    if m.0.len() >= 12 {
        l.x |= m.n(10) << 16;
        l.y |= m.n(11) << 16;
    }
    lapiz(l)
}

fn giano(m: &M, corrido: bool) -> Informe {
    match m.b(1) {
        0 => return FUERA,
        0xF1 => {
            let p = sentido(m.b(5));
            return Informe { pasos: [if m.b(3) == 1 { p } else { 0 }, if m.b(3) == 2 { p } else { 0 }], ..NADA };
        }
        0xF0 => return Informe { teclas: Some(m.n(4)), pasos: [m.grados(5) as i32, m.grados(6) as i32], ..NADA },
        b if b & 0x60 == 0x60 => return uclogic(m),
        _ => {}
    }
    let mut l = Lapiz { inclinacion: (invertido(m.grados(10)), invertido(m.grados(11))), ..m.comun(0) };
    if corrido {
        (l.x, l.y, l.presion) = (m.u16(2) | (m.n(4) & 1) << 16, m.u16(5), m.u16(7));
    } else {
        l.x |= (m.n(8) & 1) << 16;
        l.y |= (m.n(9) & 1) << 16;
    }
    lapiz(l)
}

fn con_inclinacion(m: &M, signo_y: bool) -> Informe {
    if m.b(1) == 0 {
        return FUERA;
    }
    let y = m.grados(11);
    lapiz(Lapiz { inclinacion: (m.grados(10), if signo_y { invertido(y) } else { y }), ..m.comun(0) })
}

/// Wacom Intuos de 3.ª a 5.ª generación, Pro y Cintiq.
fn intuos1(m: &M, v: &mut Memoria) -> Informe {
    let b = m.b(1);
    if m.b(0) == 0x10 && b == 0x20 {
        return NADA;
    }
    if b == 0x80 {
        return FUERA;
    }
    let x = (m.n(3) | m.n(2) << 8) << 1 | m.n(9) >> 1 & 1;
    let y = (m.n(5) | m.n(4) << 8) << 1 | m.n(9) & 1;
    if b & 0x0A == 0x0A {
        // Mensaje de giro del lápiz: el resto no cambia.
        return lapiz(Lapiz { x, y, ..v.lapiz });
    }
    if b & 0x20 != 0 {
        let inclinacion = (((m.b(7) << 1 & 0x7E | m.b(8) >> 7) as i16 - 64) as i8, ((m.b(8) & 0x7F) as i16 - 64) as i8);
        let presion = m.n(6) << 3 | (m.n(7) & 0xC0) >> 5 | m.n(1) & 1;
        v.lapiz = Lapiz { x, y, presion, botones: m.estos(1, &[1, 2]), borrador: v.borrador, inclinacion };
        return lapiz(v.lapiz);
    }
    if b == 0xC2 {
        // Dice qué herramienta se acercó.
        v.borrador = m.bit(3, 7);
    }
    NADA
}

fn intuos3(m: &M, v: &mut Memoria, extra: bool) -> Informe {
    match m.b(0) {
        2 if matches!(m.b(1) & 0xF0, 0xF0 | 0xB0) => NADA, // El mouse de la tableta.
        2 | 0x10 => intuos1(m, v),
        3 => teclas(m.n(4)),
        0x0C if extra => teclas(m.n(5) & 0x1F | (m.n(6) & 0x1F) << 5),
        0x0C => teclas(m.n(5) & 0xF | (m.n(6) & 0xF) << 4),
        _ => NADA,
    }
}

fn intuos_v2(m: &M) -> Informe {
    let i = match m.b(0) {
        0x10 => 0,
        0x1E => 1,
        0x11 => return Informe { teclas: Some(m.n(1)), anillo: anillo(m.b(4)), ..NADA },
        _ => return NADA,
    };
    let b = m.b(1 + i);
    if b & 0x60 == 0 {
        return FUERA;
    }
    lapiz(Lapiz {
        x: m.u16(2 + i) | m.n(4 + i) << 16,
        y: m.u16(5 + i) | m.n(7 + i) << 16,
        presion: m.u16(8 + i),
        botones: m.estos(1 + i, if i == 0 { &[1, 2] } else { &[1, 2, 3] }),
        borrador: b & 0x10 != 0,
        inclinacion: (m.grados(10 + i), m.grados(11 + i)),
    })
}

fn intuos_v3(m: &M) -> Informe {
    let corto = |v: i32| v.clamp(-90, 90) as i8;
    match m.b(0) {
        0x11 => {
            // Siete bits con signo por rueda.
            let r = |b: u8| ((b << 1) as i8 >> 1) as i32;
            let t = m.n(1);
            Informe { teclas: Some(t & 0xF | (m.n(3) & 1) << 4 | (t & 0xF0) << 1 | (m.n(3) & 2) << 8), pasos: [r(m.b(4)), r(m.b(5))], ..NADA }
        }
        0x1E | 0x1F if m.b(0) == 0x1F && m.b(1) != 1 => NADA,
        0x1E | 0x1F if !m.bit(2, 6) => FUERA,
        0x1E => lapiz(Lapiz {
            x: m.u16(3) | m.n(5) << 16,
            y: m.u16(6) | m.n(8) << 16,
            presion: m.u16(9),
            botones: m.estos(2, &[1, 2, 3]),
            borrador: m.bit(2, 5),
            inclinacion: (corto(m.i16(11)), corto(m.i16(13))),
        }),
        0x1F => lapiz(Lapiz { x: m.u16(3), y: m.u16(5), presion: m.u16(7), botones: m.estos(2, &[1, 2]), borrador: m.bit(2, 5), inclinacion: (m.grados(9), m.grados(11)) }),
        _ => NADA,
    }
}

/// Bamboo y Graphire: las teclas viajan con el lápiz.
fn bamboo(m: &M, t: u8) -> Informe {
    if m.b(0) != 2 {
        return NADA;
    }
    let presion = m.n(6) | (m.n(7) & 3) << 8;
    let mut r = teclas(if t == 6 { m.n(7) >> 6 } else { m.n(7) >> 3 & 0xF });
    if t != 6 {
        r.anillo = anillo(m.b(8));
    }
    if !m.bit(1, 7) {
        r.fuera = true;
    } else if !m.bit(1, 6) {
        r.lapiz = Some(Lapiz { x: m.u16(2), y: m.u16(4), presion: if m.bit(1, 0) { presion } else { 0 }, botones: m.estos(1, &[1, 2]), borrador: m.bit(1, 5), ..Default::default() });
    }
    r
}

fn genius(m: &M) -> Informe {
    let presion = if m.bit(5, 2) { m.u16(6) } else { 0 };
    lapiz(Lapiz { x: m.u16(1), y: m.u16(3), presion, botones: m.estos(5, &[3, 4]), ..Default::default() })
}

fn veikk(m: &M, grande: bool, inclina: bool) -> Informe {
    let b = m.estos(2, &[1, 2]);
    if !grande {
        return lapiz(Lapiz { botones: b, ..m.comun(1) });
    }
    let inclinacion = if inclina { (m.grados(11), m.grados(12)) } else { (0, 0) };
    lapiz(Lapiz { x: m.u16(3) | m.n(5) << 16, y: m.u16(6) | m.n(8) << 16, presion: m.u16(9), botones: b, borrador: false, inclinacion })
}

fn veikk_teclas(m: &M) -> Informe {
    teclas(if m.bit(3, 0) { m.fila(4, 12) } else { 0 })
}

fn veikk_rueda(m: &M) -> Informe {
    let p = if !m.bit(3, 0) { 0 } else if m.bit(4, 1) { 1 } else if m.bit(4, 0) { -1 } else { 0 };
    Informe { pasos: [p, 0], ..NADA }
}

/// Interpreta un mensaje, con su número de informe adelante. `None` si la familia no se conoce.
pub fn leer(familia: &str, d: &[u8], v: &mut Memoria) -> Option<Informe> {
    let m = &M(d);
    let b = m.b(1);
    Some(match familia {
        "Tablet" => lapiz(m.comun(0)),
        "Aux" => teclas(m.n(3) & 0xF),
        "UCLogic" => match b {
            0 | 0xC0 => FUERA,
            b if b & 0x40 != 0 => uclogic(m),
            _ => lapiz(m.comun(0)),
        },
        "UCLogicTilt" => match b {
            0xC0 => FUERA,
            b if b & 0x40 != 0 => uclogic(m),
            _ => con_inclinacion(m, true),
        },
        "UCLogicV1" => match (b, m.b(3)) {
            (0xE0, 1) => uclogic(m),
            (0xE0, 0x10) => Informe { pasos: [m.grados(4) as i32, 0], ..NADA },
            (b, _) if b & 0x40 != 0 => lapiz(m.comun(0)),
            _ => FUERA,
        },
        "UCLogicV2" => match b {
            0xE0 => uclogic(m),
            0xF0 => NADA,
            _ => con_inclinacion(m, false),
        },
        "Giano" => giano(m, false),
        "KamvasOffset" => giano(m, true),
        "HuionTilt" => match b {
            // El bit del medio es el botón de la rueda, que no se cuenta como tecla.
            0xE0 => teclas(m.n(4) | (m.n(5) & 0xF) << 8 | (m.n(5) >> 5) << 12 | (m.n(6) & 0xF) << 15),
            0xF0 => Informe { anillo: Some(m.b(5).checked_sub(1)), ..NADA },
            _ => con_inclinacion(m, false),
        },
        "Inspiroy" => match b {
            0xE0 | 0xE3 => uclogic(m),
            0xF1 => Informe { pasos: [sentido(m.b(5)), 0], ..NADA },
            b if b & 0x80 != 0 => con_inclinacion(m, true),
            0 => FUERA,
            _ => NADA,
        },
        "XP_Pen" | "XP_PenOffsetPressure" | "XP_PenDeco03" | "XP_PenGen2" | "XP_PenOffsetAux" => match b {
            0 | 0xC0 => FUERA,
            0xF0 if familia == "XP_PenDeco03" => {
                // La rueda manda su posición en código Gray.
                let lugar = |b: u8| [0x00, 0x40, 0xC0, 0x80].iter().position(|x| *x == b).unwrap_or(0) as i32;
                let paso = match (lugar(m.b(7)) - lugar(v.rueda)).rem_euclid(4) {
                    1 => 1,
                    3 => -1,
                    _ => 0,
                };
                v.rueda = m.b(7);
                Informe { teclas: Some(m.n(2) & 0x3F), pasos: [paso, 0], ..NADA }
            }
            0xB4 | 0xF2 | 0xF8 if matches!(familia, "XP_Pen" | "XP_PenOffsetPressure" | "XP_PenGen2") => NADA,
            0xF0 if familia == "XP_PenGen2" => xp_teclas(m, 2),
            b if familia == "XP_PenGen2" => {
                if b & 0xF0 != 0xA0 {
                    return Some(NADA);
                }
                let mut r = xp_lapiz(m, 0x1FFF);
                if let Some(l) = &mut r.lapiz {
                    l.presion |= (m.n(13) & 1) << 13;
                }
                r
            }
            b if familia == "XP_PenOffsetAux" && b & 0x20 != 0 => xp_teclas(m, 4),
            b if matches!(familia, "XP_Pen" | "XP_PenOffsetPressure") && b & 0x10 != 0 => xp_teclas(m, 2),
            _ => xp_lapiz(m, if familia == "XP_PenOffsetPressure" && m.0.len() >= 10 { 0x1FFF } else { 0xFFFF }),
        },
        "XP_PenDedicatedAux" => xp_teclas(m, 1),
        "XenceLabs" => match b {
            b if b & 0xF0 == 0xF0 => xp_teclas(m, 2),
            b if b & 0x20 != 0 => lapiz(Lapiz { borrador: m.bit(1, 6), inclinacion: (m.grados(8), m.grados(9)), ..m.comun(0) }),
            _ => FUERA,
        },
        "XENX" => match m.b(0) {
            1 if b == 0 => FUERA,
            1 => lapiz(Lapiz { botones: m.estos(1, &[1, 2]), borrador: m.bit(1, 6), ..m.comun(0) }),
            2 => teclas((0..10).fold(0, |r, k| r | ((m.b(2 + k) != 0) as u32) << k)),
            _ => NADA,
        },
        "Acepen" => match b {
            0x41 if m.b(2) & 0xF0 == 0xA0 => lapiz(Lapiz { botones: m.estos(2, &[1, 2]), inclinacion: (m.grados(9), m.grados(10)), ..m.comun(1) }),
            0x41 => FUERA,
            0x42 if m.b(4) != 0 => {
                let t = 1 << (7 - m.b(4).leading_zeros());
                v.teclas = if m.bit(3, 0) { v.teclas | t } else { v.teclas & !t };
                teclas(v.teclas)
            }
            _ => NADA,
        },
        "Veikk" | "VeikkA15" => match m.b(2) {
            _ if b == 0x43 => NADA,
            c if c & 0x20 != 0 => veikk(m, familia == "Veikk", false),
            1 => veikk_teclas(m),
            3 if familia == "Veikk" => veikk_rueda(m),
            _ if b == 0x41 => FUERA,
            _ => NADA,
        },
        "VeikkTilt" => match (b, m.b(2)) {
            (0x41, 0xC0) => FUERA,
            (0x41, _) => veikk(m, true, true),
            (0x42, 3) => veikk_rueda(m),
            (0x42, _) => veikk_teclas(m),
            _ => NADA,
        },
        "VeikkV1" => match (m.b(0), b, m.b(2)) {
            (3, ..) => {
                let tecla = |c: u8| [0x3E, 0x0C, 0x2C, 0x19, 0x06, 0, 0x1D, 0x16, 0x2E, 0x2D, 0x30, 0x2F].iter().position(|x| *x == c && c != 0).map(|k| if c == 0x19 && b != 0 { 5 } else { k });
                teclas(d.iter().skip(2).filter_map(|c| tecla(*c)).fold(0, |r, k| r | 1 << k))
            }
            (_, 0x41, c) if c & 0xF0 == 0xA0 => lapiz(m.comun(1)),
            (_, 0x41, 0xC0) => FUERA,
            _ => NADA,
        },
        "Genius" => if m.b(0) == 0x10 { lapiz(m.comun(0)) } else { NADA },
        "GeniusReportParserV2" => match m.b(0) {
            2 => genius(m),
            5 => teclas(m.b(3).checked_sub(1).map_or(0, |k| 1 << (k / 2).min(11))),
            _ => NADA,
        },
        "Silvercrest" => match m.b(0) {
            2 => genius(m),
            0x0A => Informe { teclas: Some(m.n(1) >> 2 & 7), pasos: [m.grados(2) as i32, 0], ..NADA },
            _ => NADA,
        },
        "Lifetec" => if m.b(0) == 2 && d.len() >= 8 { lapiz(Lapiz { x: m.u16(1), y: m.u16(3), presion: m.u16(6), botones: m.estos(5, &[3, 4]), ..Default::default() }) } else { NADA },
        "Bosto" => if b == 0 { FUERA } else { lapiz(Lapiz { botones: m.estos(1, &[5, 1]), ..m.comun(0) }) },
        "Fma" => match (m.b(0), b & 0x20) {
            (1, 0) => FUERA,
            (1, _) if d.len() >= 12 => {
                let g = |i| (m.i16(i) / 100).clamp(-90, 90) as i8;
                lapiz(Lapiz { botones: m.estos(1, &[1, 2]), borrador: m.bit(1, 3), inclinacion: (g(8), g(10)), ..m.comun(0) })
            }
            _ => NADA,
        },
        "RobotPen" => if b == 0x42 { lapiz(Lapiz { x: m.u16(6), y: m.u16(8), presion: m.u16(10), botones: m.estos(11, &[1]), ..Default::default() }) } else { FUERA },
        "WoodPad" => if m.b(9) & 3 == 3 {
            let presion = if m.bit(9, 2) { m.u16(10) } else { 0 };
            lapiz(Lapiz { x: m.u16(1), y: m.u16(5), presion, botones: m.estos(9, &[3, 4]), borrador: false, inclinacion: (m.grados(12), m.grados(13)) })
        } else { FUERA },
        "Intuos" => match (m.b(0), b) {
            (2, 0x80) => FUERA,
            (2, b) if b & 0x40 != 0 => lapiz(Lapiz { botones: m.estos(1, &[1, 2]), borrador: m.bit(1, 3), ..m.comun(0) }),
            (2, 0) => FUERA,
            _ => NADA,
        },
        "IntuosV1" => match m.b(0) {
            2 | 0x10 => intuos1(m, v),
            3 => teclas(m.n(4)),
            _ => NADA,
        },
        "IntuosPro" => match m.b(0) {
            2 | 0x10 => intuos1(m, v),
            3 => Informe { teclas: Some(m.n(4)), anillo: anillo(m.b(2)), ..NADA },
            _ => NADA,
        },
        "Intuos4" => match m.b(0) {
            2 | 0x10 => intuos1(m, v),
            0x0C => Informe { teclas: Some(m.n(3)), anillo: anillo(m.b(1)), ..NADA },
            _ => NADA,
        },
        "CintiqV1" => match m.b(0) {
            2 | 0x10 => intuos1(m, v),
            0x0C => teclas(m.n(5) & 1 | m.n(6) << 1 | (m.n(7) & 1) << 10 | m.n(8) << 11 | (m.n(9) & 3) << 20),
            _ => NADA,
        },
        "Intuos3" => intuos3(m, v, false),
        "Intuos3ExtraAux" => intuos3(m, v, true),
        "IntuosV2" => intuos_v2(m),
        "BambooV2Aux" => if m.b(0) == 2 { Informe { teclas: Some(m.n(1)), anillo: anillo(m.b(4)), ..NADA } } else { NADA },
        "IntuosV3" => intuos_v3(m),
        "Wacom64bAux" => {
            // Dedos y teclas en grupos de ocho bytes: solo interesan las teclas.
            let t = (0..m.b(1).min(7) as usize).map(|i| i * 8 + 2).find(|i| b != 0x81 && m.b(*i) == 0x80);
            t.map_or(NADA, |i| teclas(m.n(i + 1) & 0xF))
        }
        "Bamboo" => bamboo(m, 3),
        "Graphire" => bamboo(m, 6),
        "BambooPad" => match (m.b(0), b) {
            (0x10, 1) => lapiz(Lapiz { botones: m.estos(2, &[1]), borrador: m.bit(2, 3), ..m.comun(1) }),
            (0x10, 6) => teclas(match m.b(23) {
                1 => 1,
                2 => 2,
                _ => 0,
            }),
            _ => NADA,
        },
        "PL" => {
            if b & 0x40 == 0 {
                v.cerca = false;
                return Some(FUERA);
            }
            if !v.cerca {
                (v.cerca, v.borrador) = (true, m.bit(4, 5));
            }
            lapiz(Lapiz {
                x: ((m.n(1) & 3) << 14) + (m.n(2) << 7) + m.n(3),
                y: ((m.n(4) & 3) << 14) + (m.n(5) << 7) + m.n(6),
                presion: ((m.n(7) ^ 0x40) << 2) + ((m.n(4) & 0x40) >> 5) + ((m.n(4) & 4) >> 2),
                botones: m.bit(4, 4) as u8 | ((m.bit(4, 5) && !v.borrador) as u8) << 1,
                borrador: v.borrador && m.bit(4, 5),
                ..Default::default()
            })
        }
        "PTU" => if m.bit(1, 5) { lapiz(Lapiz { botones: m.estos(1, &[1, 4]), borrador: m.bit(1, 2), ..m.comun(0) }) } else { FUERA },
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn uno(f: &str, d: &[u8]) -> Informe {
        leer(f, d, &mut Memoria::default()).unwrap()
    }

    #[test]
    fn huion() {
        // Lápiz tocando con el primer botón, en 0x1234, 0x0567, a media presión e inclinado.
        let l = uno("UCLogicTilt", &[8, 0x83, 0x34, 0x12, 0x67, 5, 0, 0x10, 0, 0, 10, 20]).lapiz.unwrap();
        assert_eq!(l, Lapiz { x: 0x1234, y: 0x567, presion: 0x1000, botones: 1, borrador: false, inclinacion: (10, -20) });
        assert_eq!(uno("UCLogicTilt", &[8, 0xE0, 1, 1, 0b101, 0, 0, 0, 0, 0, 0, 0]).teclas, Some(5));
        assert!(uno("UCLogicTilt", &[8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).fuera);
        let l = uno("Giano", &[8, 0x81, 0, 0, 0, 0, 9, 0, 1, 1, 0x80, 0]).lapiz.unwrap();
        assert_eq!((l.x, l.y, l.presion, l.inclinacion), (0x10000, 0x10000, 9, (127, 0)));
        assert_eq!(uno("Giano", &[8, 0xF1, 1, 2, 0, 2, 0, 0, 0, 0, 0, 0]).pasos, [0, -1]);
    }

    #[test]
    fn xp_pen() {
        let l = uno("XP_Pen", &[2, 0xA5, 1, 0, 2, 0, 3, 0, 5, 0xFB, 1, 0]).lapiz.unwrap();
        assert_eq!(l, Lapiz { x: 0x10001, y: 2, presion: 3, botones: 2, borrador: false, inclinacion: (5, -5) });
        assert_eq!(uno("XP_Pen", &[2, 0xF0, 4, 0, 0, 0, 0, 2, 0, 0]), Informe { teclas: Some(4), pasos: [-1, 0], ..NADA });
        assert!(uno("XP_Pen", &[2, 0xC0, 0, 0, 0, 0, 0, 0]).fuera);
        let l = uno("XP_PenGen2", &[2, 0xA1, 0, 0, 0, 0, 0xFF, 0x3F, 0, 0, 0, 0, 0, 1]).lapiz.unwrap();
        assert_eq!(l.presion, 0x3FFF);
        let mut v = Memoria::default();
        let mut paso = |b| leer("XP_PenDeco03", &[2, 0xF0, 0, 0, 0, 0, 0, b], &mut v).unwrap().pasos[0];
        assert_eq!([paso(0x40), paso(0xC0), paso(0x40), paso(0)], [1, 1, -1, -1]);
    }

    #[test]
    fn wacom() {
        let l = uno("Intuos", &[2, 0xE2, 1, 1, 2, 0, 0xFF, 7, 0, 0]).lapiz.unwrap();
        assert_eq!((l.x, l.y, l.presion, l.botones), (0x101, 2, 0x7FF, 1));
        assert!(uno("Intuos", &[2, 0x80, 0, 0, 0, 0, 0, 0, 0, 0]).fuera);
        let mut v = Memoria::default();
        // Se acerca el borrador y después se mueve.
        assert_eq!(leer("IntuosPro", &[2, 0xC2, 0, 0x80, 0, 0, 0, 0, 0, 0], &mut v), Some(NADA));
        let l = leer("IntuosPro", &[2, 0xE1, 0, 1, 0, 2, 0xFF, 0xE0, 0x40, 3], &mut v).unwrap().lapiz.unwrap();
        assert_eq!(l, Lapiz { x: 3, y: 5, presion: 0x7FF, botones: 0, borrador: true, inclinacion: (0, 0) });
        let l = uno("IntuosV2", &[0x10, 0x61, 1, 0, 1, 2, 0, 0, 0, 1, 7, 0xF9]).lapiz.unwrap();
        assert_eq!(l, Lapiz { x: 0x10001, y: 2, presion: 256, botones: 0, borrador: false, inclinacion: (7, -7) });
        assert_eq!(uno("IntuosV2", &[0x11, 3, 0, 0, 0x85]), Informe { teclas: Some(3), anillo: Some(Some(5)), ..NADA });
        assert_eq!(uno("IntuosV3", &[0x11, 0x10, 0, 1, 0x7F, 1]), Informe { teclas: Some(0x30), pasos: [-1, 1], ..NADA });
        assert_eq!(uno("Bamboo", &[2, 0, 0, 0, 0, 0, 0, 0x08, 0]), Informe { teclas: Some(1), fuera: true, anillo: Some(None), ..NADA });
    }

    #[test]
    fn mensajes_cortos_no_rompen() {
        for t in crate::tabletas::modelos() {
            for i in t.lapiz.iter().chain(&t.aparte) {
                for largo in 0..40 {
                    for relleno in [0, 1, 2, 0x10, 0x42, 0x80, 0xF0, 0xFF] {
                        assert!(leer(&i.familia, &vec![relleno; largo], &mut Memoria::default()).is_some(), "{}", i.familia);
                    }
                }
            }
        }
    }
}
