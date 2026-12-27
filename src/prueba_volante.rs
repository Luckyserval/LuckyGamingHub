//! Prueba guiada de un volante o pedales: quieto, en movimiento y otra vez quieto, con un resumen para copiar.

use crate::volantes::{Ajuste, Aparato, Aprendido, EJE_X, Eje, PEDALES, Tipo, nombre_eje};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fase {
    /// Antes de tocar nada.
    Quieto,
    Mover,
    /// Todo suelto: se ve si vuelve al mismo lugar.
    Soltar,
    /// Aviso antes de que el volante se mueva solo.
    Avisar,
    /// Un tirón hacia cada lado: se mide si el volante se mueve.
    Fuerza,
    /// ¿Los sentiste?
    Preguntar,
    Lista,
}

const QUIETO: Duration = Duration::from_secs(3);
const MOVER: Duration = Duration::from_secs(90);
/// Al soltar, el primer segundo es el pedal que todavía sube.
const SUBE: Duration = Duration::from_secs(1);
const SOLTAR: Duration = Duration::from_secs(4);
pub const AVISAR: Duration = Duration::from_secs(5);
/// Lo que puede tardar un volante que no contesta.
const SIN_RESPUESTA: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sentido {
    LosDos,
    Uno,
    Ninguno,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rango(f32, f32);

impl Rango {
    fn sumar(r: &mut Option<Self>, v: f32) {
        let x = r.get_or_insert(Self(v, v));
        (x.0, x.1) = (x.0.min(v), x.1.max(v));
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Medida {
    antes: Option<Rango>,
    todo: Option<Rango>,
    despues: Option<Rango>,
}

#[derive(Clone, Debug)]
pub struct Prueba {
    pub ruta: String,
    pub fase: Fase,
    desde: Instant,
    inicio: Instant,
    dura: Duration,
    ejes: BTreeMap<Eje, Medida>,
    botones: BTreeSet<u16>,
    /// Si el volante admite la prueba de fuerza.
    con_fuerza: bool,
    /// La orden ya salió: se manda una sola vez.
    pub enviada: bool,
    /// Qué contestó el volante, y cuándo.
    respuesta: Option<(Result<(), String>, Instant)>,
    sentido: Option<Sentido>,
    /// Dónde estuvo el volante durante los tirones.
    giro: Option<Rango>,
    lecturas: u32,
    /// Comienzo de cada fase, en segundos.
    fases: Vec<(Fase, f32)>,
    /// Valores de cada eje cada medio segundo, en milésimos de su recorrido.
    curva: Vec<(f32, BTreeMap<Eje, u16>)>,
    /// Botones, en el orden en que se apretaron y soltaron.
    pulsos: Vec<(f32, u16, bool)>,
    abajo: BTreeSet<u16>,
}

const CADA: f32 = 0.5;
const PULSOS: usize = 150;

impl Prueba {
    pub fn nueva(a: &Aparato, ahora: Instant) -> Self {
        Self { ruta: a.ruta.clone(), con_fuerza: a.ajuste != Ajuste::No, enviada: false, respuesta: None, sentido: None, giro: None, fase: Fase::Quieto, desde: ahora, inicio: ahora, dura: Duration::ZERO, ejes: BTreeMap::new(), botones: BTreeSet::new(), lecturas: 0, fases: Vec::new(), curva: Vec::new(), pulsos: Vec::new(), abajo: BTreeSet::new() }
    }

    fn pasar(&mut self, f: Fase, ahora: Instant) {
        (self.fase, self.desde) = (f, ahora);
        self.fases.push((f, (ahora - self.inicio).as_secs_f32()));
        if f == Fase::Lista {
            self.dura = ahora - self.inicio;
        }
    }

    pub fn terminar(&mut self, ahora: Instant) {
        if self.fase == Fase::Mover {
            self.pasar(Fase::Soltar, ahora);
        }
    }

    pub fn contesto(&mut self, r: Result<(), String>, ahora: Instant) {
        if self.fase == Fase::Fuerza {
            self.respuesta = Some((r, ahora));
        }
    }

    pub fn sintio(&mut self, s: Sentido, ahora: Instant) {
        if self.fase == Fase::Preguntar {
            self.sentido = Some(s);
            self.pasar(Fase::Lista, ahora);
        }
    }

    /// Termina sin la prueba de fuerza.
    pub fn saltar(&mut self, ahora: Instant) {
        if self.fase == Fase::Avisar {
            self.pasar(Fase::Lista, ahora);
        }
    }

    /// Lo que falta para que el volante se mueva.
    pub fn falta(&self, ahora: Instant) -> u64 {
        AVISAR.saturating_sub(ahora - self.desde).as_secs_f32().ceil() as u64
    }

    pub fn avanzar(&mut self, ahora: Instant) {
        let t = ahora - self.desde;
        match self.fase {
            Fase::Quieto if t >= QUIETO => self.pasar(Fase::Mover, ahora),
            Fase::Mover if t >= MOVER => self.pasar(Fase::Soltar, ahora),
            Fase::Soltar if t >= SOLTAR => self.pasar(if self.con_fuerza { Fase::Avisar } else { Fase::Lista }, ahora),
            Fase::Avisar if t >= AVISAR => self.pasar(Fase::Fuerza, ahora),
            Fase::Fuerza => match &self.respuesta {
                // Medio segundo más, por si el volante todavía se mueve.
                Some((Ok(()), c)) if ahora - *c >= Duration::from_millis(500) => self.pasar(Fase::Preguntar, ahora),
                // Si no aceptó la orden no hay nada que sentir.
                Some((Err(_), _)) => self.pasar(Fase::Lista, ahora),
                None if t >= SIN_RESPUESTA => self.pasar(Fase::Lista, ahora),
                _ => {}
            },
            _ => {}
        }
    }

    pub fn sumar(&mut self, a: &Aparato, ahora: Instant) {
        self.avanzar(ahora);
        if self.fase == Fase::Fuerza && let Some((_, v)) = a.direccion() {
            Rango::sumar(&mut self.giro, v);
        }
        if matches!(self.fase, Fase::Preguntar | Fase::Lista) {
            return;
        }
        self.lecturas += 1;
        let t = (ahora - self.inicio).as_secs_f32();
        if self.curva.last().is_none_or(|c| t - c.0 >= CADA) {
            self.curva.push((t, a.ejes.iter().map(|(e, v)| (*e, (v * 1000.0).round() as u16)).collect()));
        }
        let ahora_abajo: BTreeSet<u16> = a.apretados.iter().copied().collect();
        for b in ahora_abajo.symmetric_difference(&self.abajo) {
            if self.pulsos.len() < PULSOS {
                self.pulsos.push((t, *b, ahora_abajo.contains(b)));
            }
        }
        self.abajo = ahora_abajo;
        for (e, v) in &a.ejes {
            let m = self.ejes.entry(*e).or_default();
            if matches!(self.fase, Fase::Quieto | Fase::Mover | Fase::Soltar) {
                Rango::sumar(&mut m.todo, *v);
            }
            match self.fase {
                Fase::Quieto => Rango::sumar(&mut m.antes, *v),
                Fase::Soltar if ahora - self.desde >= SUBE => Rango::sumar(&mut m.despues, *v),
                _ => {}
            }
        }
        if self.fase == Fase::Mover {
            self.botones.extend(&a.apretados);
        }
    }

    fn fuerza(&self, a: &Aparato, g: &Aprendido) -> String {
        if !self.con_fuerza {
            return "este modelo no la admite en la app".into();
        }
        let r = match &self.respuesta {
            Some((Ok(()), _)) => "el volante aceptó los dos tirones".to_string(),
            Some((Err(e), _)) => return format!("falló. {e}"),
            None if self.enviada => return "se envió, pero no hubo respuesta".into(),
            None => return "no se hizo".into(),
        };
        let grados = self.giro.map_or(0.0, |x| (x.1 - x.0) * a.giro.or(g.giro).unwrap_or(900) as f32);
        let s = match self.sentido {
            Some(Sentido::LosDos) => "se sintieron los dos",
            Some(Sentido::Uno) => "se sintió uno solo",
            Some(Sentido::Ninguno) => "no se sintió ninguno",
            None => "sin respuesta de la persona",
        };
        format!("{r}, giró {grados:.1}° y {s}").replace('.', ",")
    }

    /// No lleva la ruta del aparato ni nada de la persona.
    pub fn resumen(&self, a: &Aparato, g: &Aprendido) -> String {
        let mut t = format!("LuckyHub {}, prueba de {} ({})\nDuró {} s\n", crate::actualizar::VERSION, a.nombre, a.clave, self.dura.as_secs());
        let texto = |r: Option<Rango>, f: &dyn Fn(f32) -> f32| {
            r.map_or("sin datos".into(), |r| {
                let (x, y) = (f(r.0) * 100.0, f(r.1) * 100.0);
                format!("{:.1} a {:.1} %", x.min(y), x.max(y)).replace("-0.0 ", "0.0 ").replace('.', ",")
            })
        };
        let mut vistos = Vec::new();
        t += "\nPedales (sin el margen que aplica la app)\n";
        for (p, n) in PEDALES {
            let ejes: Vec<_> = self.ejes.keys().map(|e| (*e, 0.0)).collect();
            let Some((r, m)) = g.recorrido(p, &ejes).and_then(|r| Some((r, self.ejes.get(&r.eje)?))) else { continue };
            vistos.push(r.eje);
            let f = |v: f32| (v - r.suelto) / (r.fondo - r.suelto);
            t += &format!("- {n} ({}): suelto {} antes y {} después; recorrido {}\n", nombre_eje(r.eje), texto(m.antes, &f), texto(m.despues, &f), texto(m.todo, &f));
            let peor = |x: Option<Rango>| x.map_or(0.0, |x| r.valor(x.0).max(r.valor(x.1)));
            let mut nota = |s: &str| t += &format!("  > {s}\n");
            if m.todo.is_some_and(|x| (x.1 - x.0).abs() < 0.05) {
                nota("No se movió durante la prueba.");
                continue;
            }
            if [m.antes, m.despues].into_iter().flatten().any(|x| f(x.0).min(f(x.1)) < -0.05) {
                nota("Se lo identificó a medio pisar: suéltalo y usa «Poner en 0 %».");
            }
            if peor(m.antes).max(peor(m.despues)) > 0.005 {
                nota("Suelto no llega a 0 %: usa «Poner en 0 %». Si vuelve a pasar, el pedal no regresa siempre al mismo punto.");
            }
            if [m.antes, m.despues].into_iter().flatten().any(|x| (f(x.1) - f(x.0)).abs() > 0.03) {
                nota("El valor cambia estando quieto: el sensor puede estar sucio o gastado.");
            }
            if peor(m.todo) < 0.95 {
                nota("No llegó a fondo: písalo del todo o identifícalo de nuevo.");
            }
        }
        if vistos.is_empty() {
            t += "- Ninguno identificado\n";
        }
        t += "\nOtros ejes\n";
        for (e, m) in self.ejes.iter().filter(|(e, _)| !vistos.contains(e)) {
            t += &format!("- {}: quieto {} antes y {} después; recorrido {}\n", nombre_eje(*e), texto(m.antes, &|v| v), texto(m.despues, &|v| v), texto(m.todo, &|v| v));
        }
        if self.ejes.len() == vistos.len() {
            t += "- Ninguno\n";
        }
        let l: Vec<_> = self.botones.iter().map(|b| b.to_string()).collect();
        t += &format!("\nBotones apretados: {} de {}{}\n", l.len(), a.botones, if l.is_empty() { String::new() } else { format!(" ({})", l.join(", ")) });
        let l: Vec<_> = g.marchas.iter().filter(|(_, b)| self.botones.contains(b)).map(|(m, _)| crate::volantes::nombre_marcha(*m)).collect();
        if !g.marchas.is_empty() {
            t += &format!("Marchas puestas: {} de {} ({})\n", l.len(), g.marchas.len(), l.join(", "));
        }
        let mut aj = Vec::new();
        let mut uno = |n: &str, v: Option<u16>, u: &str| aj.extend(v.map(|v| format!("{n} {v}{u}")));
        uno("giro", a.giro.or(g.giro), "°");
        uno("fuerza", a.fuerza.map(u16::from), " %");
        uno("centrado", g.centrado.map(u16::from), " %");
        uno("amortiguación", g.amortiguacion.map(u16::from), " %");
        uno("fricción", g.friccion.map(u16::from), " %");
        t += &format!("Prueba de fuerza: {}\n", self.fuerza(a, g));
        t += &format!("Ajustes elegidos en la app: {}\n", if aj.is_empty() { "ninguno".into() } else { aj.join(", ") });
        if a.ajuste == crate::volantes::Ajuste::Hidpp {
            t += &format!("Comunicación con el volante: {}\n", a.fallo.as_deref().unwrap_or("bien"));
        }
        t
    }
}

/// Junta los valores repetidos: «0×3 512 1000×8».
fn repetidos(l: impl Iterator<Item = Option<u16>>) -> String {
    let mut r: Vec<(Option<u16>, u32)> = Vec::new();
    for v in l {
        match r.last_mut() {
            Some(x) if x.0 == v => x.1 += 1,
            _ => r.push((v, 1)),
        }
    }
    let uno = |(v, n): &(Option<u16>, u32)| {
        let v = v.map_or("?".into(), |v| v.to_string());
        if *n > 1 { format!("{v}×{n}") } else { v }
    };
    r.iter().map(uno).collect::<Vec<_>>().join(" ")
}

impl Prueba {
    /// El resumen y todo lo que hace falta para encontrar una falla sin tener el aparato.
    pub fn informe(&self, a: &Aparato, g: &Aprendido, registro: &[String]) -> String {
        let mut t = self.resumen(a, g);
        t += "\n--- Detalle técnico ---\n";
        t += &format!("Tipo: {:?} · ajustes: {:?} · informa giro {:?} y fuerza {:?}\n", a.tipo, a.ajuste, a.giro, a.fuerza);
        t += &format!("Datos: {}\n", a.formato);
        let f: Vec<_> = self.fases.iter().map(|(n, s)| format!("{n:?} {s:.1} s").to_lowercase()).collect();
        t += &format!("Fases: quieto 0.0 s, {} · {} lecturas\n", f.join(", "), self.lecturas);
        t += "\nCalibración guardada (0 a 1, en bruto)\n";
        for (p, r) in &g.pedales {
            t += &format!("- {p:?}: {} ({:X}), suelto {:.4}, fondo {:.4}\n", nombre_eje(r.eje), r.eje, r.suelto, r.fondo);
        }
        if g.pedales.is_empty() {
            t += "- Ninguna\n";
        }
        let l: Vec<_> = g.marchas.iter().map(|(m, b)| format!("{} = botón {b}", crate::volantes::nombre_marcha(*m))).collect();
        t += &format!("- Marchas: {}\n", if l.is_empty() { "ninguna".into() } else { l.join(", ") });
        t += "\nEjes en bruto (0 a 1): quieto antes | todo | quieto después\n";
        let r = |r: Option<Rango>| r.map_or("sin datos".into(), |r| format!("{:.4} a {:.4}", r.0, r.1));
        for (e, m) in &self.ejes {
            t += &format!("- {} ({e:X}): {} | {} | {}\n", nombre_eje(*e), r(m.antes), r(m.todo), r(m.despues));
        }
        t += "\nRecorrido cada 0,5 s (milésimos; ×n es repetido)\n";
        for e in self.ejes.keys() {
            t += &format!("- {}: {}\n", nombre_eje(*e), repetidos(self.curva.iter().map(|c| c.1.get(e).copied())));
        }
        let l: Vec<_> = self.pulsos.iter().map(|(s, b, si)| format!("{s:.1}{}{b}", if *si { "+" } else { "-" })).collect();
        t += &format!("\nBotones en orden (segundo, + aprieta o - suelta, número)\n{}{}\n", if l.is_empty() { "ninguno".into() } else { l.join(" ") }, if l.len() == PULSOS { " …" } else { "" });
        t += "\nMensajes con el volante\n";
        t + &if registro.is_empty() { "ninguno\n".into() } else { registro.join("\n") + "\n" }
    }
}

impl Aparato {
    /// El eje con el que se dobla.
    pub fn direccion(&self) -> Option<(Eje, f32)> {
        let e = |e| self.ejes.iter().find(|x| x.0 == e).copied();
        e(0x2_00C8).or_else(|| e(EJE_X).filter(|_| self.tipo == Tipo::Volante))
    }
}

/// Una prueba terminada, para mirar la página sin tener un volante.
pub fn ejemplo(a: &Aparato) -> Prueba {
    let t = Instant::now();
    let mut p = Prueba::nueva(a, t);
    let mut a = a.clone();
    for (s, v) in [(0, 0.02), (1, 0.03), (4, 1.0)] {
        a.ejes.iter_mut().for_each(|e| e.1 = v);
        p.sumar(&a, t + Duration::from_secs(s));
    }
    p.terminar(t + Duration::from_secs(9));
    a.ejes.iter_mut().for_each(|e| e.1 = 0.11);
    p.sumar(&a, t + Duration::from_secs(11));
    p.avanzar(t + Duration::from_secs(13));
    p
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::volantes::{Control, Pedal, Recorrido};

    #[test]
    fn prueba_guiada() {
        let c = Control::simulado(true);
        let mut a = c.vista.lock().unwrap().lista[0].clone();
        let mut g = Aprendido::default();
        g.pedales.insert(Pedal::Embrague, Recorrido { eje: 0x1_0035, suelto: 1.0, fondo: 0.0 });
        g.marchas.insert(0, 15);
        g.marchas.insert(1, 9);
        let t = Instant::now();
        let mut p = Prueba::nueva(&a, t);
        let mut poner = |p: &mut Prueba, v: f32, ms: u64| {
            a.ejes.iter_mut().find(|e| e.0 == 0x1_0035).unwrap().1 = v;
            p.sumar(&a, t + Duration::from_millis(ms));
        };
        poner(&mut p, 1.0, 0);
        poner(&mut p, 0.97, 2000);
        assert_eq!(p.fase, Fase::Quieto);
        p.terminar(t);
        assert_eq!(p.fase, Fase::Quieto);
        poner(&mut p, 0.0, 3100);
        assert_eq!(p.fase, Fase::Mover);
        p.terminar(t + Duration::from_secs(10));
        poner(&mut p, 0.5, 10_500);
        poner(&mut p, 0.88, 12_000);
        poner(&mut p, 0.9, 13_000);
        poner(&mut p, 0.2, 14_000);
        // Un G29 admite la fuerza: avisa, espera la respuesta y pregunta.
        assert_eq!((p.fase, p.falta(t + Duration::from_millis(14_000))), (Fase::Avisar, 5));
        p.contesto(Ok(()), t);
        assert!(p.respuesta.is_none());
        let en = |ms| t + Duration::from_millis(ms);
        let mut gira = |p: &mut Prueba, v: f32, ms: u64| {
            a.ejes.iter_mut().find(|e| e.0 == EJE_X).unwrap().1 = v;
            p.sumar(&a, en(ms));
        };
        gira(&mut p, 0.5, 19_100);
        assert_eq!(p.fase, Fase::Fuerza);
        gira(&mut p, 0.51, 19_400);
        p.enviada = true;
        p.contesto(Ok(()), en(19_800));
        gira(&mut p, 0.49, 20_000);
        gira(&mut p, 0.9, 20_400);
        assert_eq!(p.fase, Fase::Preguntar);
        let mut otra = p.clone();
        p.sintio(Sentido::LosDos, en(22_000));
        assert_eq!(p.fase, Fase::Lista);
        a.ejes.iter_mut().find(|e| e.0 == EJE_X).unwrap().1 = 0.58;
        let r = p.resumen(&a, &g);
        assert!(r.contains("Prueba de fuerza: el volante aceptó los dos tirones, giró 18,0° y se sintieron los dos"));
        // Los tirones no cuentan como recorrido.
        assert!(r.contains("- Eje X: quieto 58,0 a 58,0 % antes y 58,0 a 58,0 % después; recorrido 58,0 a 58,0 %"));
        (otra.fase, otra.respuesta) = (Fase::Fuerza, None);
        otra.contesto(Err("No contestó".into()), en(23_000));
        otra.avanzar(en(23_000));
        assert!(otra.fase == Fase::Lista && otra.resumen(&a, &g).contains("Prueba de fuerza: falló. No contestó"));
        println!("{r}");
        assert!(r.contains("- Embrague (Giro Z): suelto 0,0 a 3,0 % antes y 10,0 a 12,0 % después; recorrido 0,0 a 100,0 %"));
        assert!(r.contains("Suelto no llega a 0 %") && !r.contains("No llegó a fondo") && !r.contains("cambia estando quieto"));
        let i = p.informe(&a, &g, &["[1.00 s] > 11 FF".into()]);
        println!("{i}");
        assert!(i.starts_with(&r) && i.contains("- Embrague: Giro Z (10035), suelto 1.0000, fondo 0.0000") && i.contains("- Giro Z: 1000 970 0 500 880 900 200"));
        assert!(i.contains("0.0+5 0.0+15") && i.ends_with("[1.00 s] > 11 FF\n"));
        assert_eq!(repetidos([Some(1), Some(1), None, Some(2)].into_iter()), "1×2 ? 2");
        assert!(r.contains("Botones apretados: 2 de 25 (5, 15)") && r.contains("Marchas puestas: 1 de 2 (R)"));
    }
}
