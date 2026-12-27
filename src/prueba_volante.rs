//! Prueba guiada de un volante o pedales: quieto, en movimiento y otra vez quieto, con un resumen para copiar.

use crate::volantes::{Aparato, Aprendido, Eje, PEDALES, nombre_eje};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fase {
    /// Antes de tocar nada.
    Quieto,
    Mover,
    /// Todo suelto: se ve si vuelve al mismo lugar.
    Soltar,
    Lista,
}

const QUIETO: Duration = Duration::from_secs(3);
const MOVER: Duration = Duration::from_secs(90);
/// Al soltar, el primer segundo es el pedal que todavía sube.
const SUBE: Duration = Duration::from_secs(1);
const SOLTAR: Duration = Duration::from_secs(4);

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
}

impl Prueba {
    pub fn nueva(ruta: &str, ahora: Instant) -> Self {
        Self { ruta: ruta.into(), fase: Fase::Quieto, desde: ahora, inicio: ahora, dura: Duration::ZERO, ejes: BTreeMap::new(), botones: BTreeSet::new() }
    }

    fn pasar(&mut self, f: Fase, ahora: Instant) {
        (self.fase, self.desde) = (f, ahora);
        if f == Fase::Lista {
            self.dura = ahora - self.inicio;
        }
    }

    pub fn terminar(&mut self, ahora: Instant) {
        if self.fase == Fase::Mover {
            self.pasar(Fase::Soltar, ahora);
        }
    }

    pub fn avanzar(&mut self, ahora: Instant) {
        let t = ahora - self.desde;
        match self.fase {
            Fase::Quieto if t >= QUIETO => self.pasar(Fase::Mover, ahora),
            Fase::Mover if t >= MOVER => self.pasar(Fase::Soltar, ahora),
            Fase::Soltar if t >= SOLTAR => self.pasar(Fase::Lista, ahora),
            _ => {}
        }
    }

    pub fn sumar(&mut self, a: &Aparato, ahora: Instant) {
        self.avanzar(ahora);
        if self.fase == Fase::Lista {
            return;
        }
        for (e, v) in &a.ejes {
            let m = self.ejes.entry(*e).or_default();
            Rango::sumar(&mut m.todo, *v);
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
        t + &format!("Ajustes elegidos en la app: {}\n", if aj.is_empty() { "ninguno".into() } else { aj.join(", ") })
    }
}

/// Una prueba terminada, para mirar la página sin tener un volante.
pub fn ejemplo(a: &Aparato) -> Prueba {
    let t = Instant::now();
    let mut p = Prueba::nueva(&a.ruta, t);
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
        let mut p = Prueba::nueva(&a.ruta, t);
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
        assert_eq!(p.fase, Fase::Lista);
        let r = p.resumen(&a, &g);
        println!("{r}");
        assert!(r.contains("- Embrague (Giro Z): suelto 0,0 a 3,0 % antes y 10,0 a 12,0 % después; recorrido 0,0 a 100,0 %"));
        assert!(r.contains("Suelto no llega a 0 %") && !r.contains("No llegó a fondo") && !r.contains("cambia estando quieto"));
        assert!(r.contains("Botones apretados: 2 de 25 (5, 15)") && r.contains("Marchas puestas: 1 de 2 (R)"));
    }
}
