//! Página de volantes, pedales y cambios.

use super::*;
use crate::volantes::{self, Ajuste, Aparato, Aprendido, Aprendiz, MARCHAS, Orden, PEDALES, Pedal, Reposo, Tipo};
use crate::prueba_volante::{Fase, Prueba, Sentido};
use std::time::Instant;

/// Lo que se está identificando, y en qué aparato.
enum Aprende {
    Pedal(String, Pedal, Aprendiz),
    Marcha(String, u8, Vec<u16>),
    /// Dónde descansan los pedales.
    Reposo(String, Reposo),
}

#[derive(Default)]
pub struct Pagina {
    aprende: Option<Aprende>,
    copiado: Option<Instant>,
    /// Mostrar también mandos y joysticks.
    otros: bool,
}

fn barra(ui: &mut Ui, titulo: &str, v: Option<f32>, pide: Option<&str>) -> bool {
    let activo = pide.is_some();
    let (r, resp) = ui.allocate_exact_size(vec2(84.0, 150.0), Sense::click());
    let caja = Rect::from_min_max(r.min + vec2(22.0, 0.0), pos2(r.right() - 22.0, r.bottom() - 40.0));
    let borde = if activo { Stroke::new(2.0, tema().pluma) } else { Stroke::new(1.0, if resp.hovered() { tema().suave } else { tema().borde }) };
    ui.painter().rect(caja, 5, tema().fondo, borde, StrokeKind::Inside);
    if let Some(v) = v {
        let alto = (caja.height() - 6.0) * v;
        ui.painter().rect_filled(Rect::from_min_max(pos2(caja.left() + 3.0, caja.bottom() - 3.0 - alto), caja.max - vec2(3.0, 3.0)), 3, tema().pluma);
    }
    let abajo = pide.map(String::from).unwrap_or_else(|| v.map_or("Identificar".into(), |v| format!("{:.0} %", v * 100.0)));
    ui.painter().text(pos2(r.center().x, r.bottom() - 27.0), Align2::CENTER_CENTER, titulo, FontId::proportional(12.0), tema().texto);
    ui.painter().text(pos2(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, abajo, FontId::proportional(11.5), if activo { tema().pluma } else { tema().suave });
    resp.on_hover_text("Toca para identificarlo: písalo a fondo y suéltalo").clicked()
}

fn volante(ui: &mut Ui, v: f32, giro: u16) {
    let (r, _) = ui.allocate_exact_size(vec2(170.0, 150.0), Sense::hover());
    let grados = (v - 0.5) * giro as f32;
    let c = pos2(r.center().x, r.top() + 62.0);
    let radio = 56.0;
    let p = ui.painter();
    p.circle_stroke(c, radio, Stroke::new(9.0, tema().borde));
    for a in [0.0f32, 90.0, 180.0] {
        let a = (a + grados).to_radians();
        p.line_segment([c, c + vec2(a.cos(), a.sin()) * (radio - 4.0)], Stroke::new(7.0, tema().borde));
    }
    // La marca de arriba muestra hacia dónde gira.
    let a = (grados - 90.0).to_radians();
    let d = vec2(a.cos(), a.sin());
    p.line_segment([c + d * (radio - 5.0), c + d * (radio + 5.0)], Stroke::new(6.0, tema().pluma));
    p.circle_filled(c, 15.0, tema().elegido);
    p.text(pos2(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, format!("{grados:.0}°"), FontId::proportional(13.0), tema().texto);
}

impl App {
    pub(super) fn volantes(&mut self, ui: &mut Ui) {
        let (l, buscado, error) = self.volantes.vista.lock().unwrap().mirar();
        self.aprender(&l);
        if matches!(self.vol.aprende, Some(Aprende::Pedal(..) | Aprende::Reposo(..))) {
            // El tiempo de espera corre aunque el aparato no mande nada nuevo.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Volantes, pedales y cambios").size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let otros = l.iter().filter(|a| a.tipo == Tipo::Otro).count();
                if otros > 0 {
                    ui.checkbox(&mut self.vol.otros, format!("Mostrar otros controles ({otros})")).on_hover_text("Por si tu volante no se reconoció, o para probar un mando");
                }
            });
        });
        ui.add_space(8.0);
        if let Some(e) = error {
            ui.colored_label(tema().mal, e);
            ui.add_space(6.0);
        }
        // Desarrollo: baja la página para la foto.
        let bajar = if cfg!(debug_assertions) { std::env::var("LUCKY_BAJAR").ok().and_then(|v| v.parse().ok()) } else { None };
        let mut area = ScrollArea::vertical().auto_shrink(false);
        if let Some(y) = bajar {
            area = area.vertical_scroll_offset(y);
        }
        area.show(ui, |ui| {
            let mut hay = false;
            let otros = self.vol.otros;
            for a in l.iter().filter(|a| a.tipo != Tipo::Otro || otros) {
                hay = true;
                ui.push_id(&a.ruta, |ui| self.aparato(ui, a));
            }
            if !hay {
                suave(ui, if buscado { "No hay volantes, pedales ni cambios conectados. Conecta uno por USB y aparece solo." } else { "Buscando…" });
            }
            ui.add_space(4.0);
            let t = RichText::new("Datos de Linux y linux-steering-wheels").size(9.0).color(tema().suave.gamma_multiply(0.7));
            ui.add(Hyperlink::from_label_and_url(t, "https://github.com/JacKeTUs/linux-steering-wheels"));
        });
    }

    pub(super) fn dejar_volantes(&mut self) {
        self.vol.aprende = None;
        // Sin la página no se lee: una prueba a medias no serviría.
        let mut v = self.volantes.vista.lock().unwrap();
        v.prueba = v.prueba.take().filter(|p| p.fase == Fase::Lista);
    }

    fn probar_volante(&mut self, ui: &mut Ui, a: &Aparato, g: &Aprendido) {
        let ahora = Instant::now();
        let (mut empezar, mut cerrar, mut terminar, mut saltar, mut sentido) = (false, false, false, false, None);
        let p = {
            let mut v = self.volantes.vista.lock().unwrap();
            v.prueba.as_mut().filter(|p| p.ruta == a.ruta).map(|p| {
                p.avanzar(ahora);
                if p.fase == Fase::Fuerza && !p.enviada {
                    p.enviada = true;
                    self.volantes.enviar(Orden::Probar(a.ruta.clone()));
                }
                p.clone()
            })
        };
        ui.add_space(6.0);
        match &p {
            None => empezar = ui.button("Iniciar prueba").on_hover_text("Mide los pedales, el giro, los botones y, en los Logitech compatibles, la fuerza. Al final arma un resumen para copiar").clicked(),
            Some(p) if p.fase == Fase::Lista => {
                let t = p.resumen(a, g);
                ui.horizontal(|ui| {
                    if ui.add(super::principal("Copiar resumen completo").min_size(vec2(210.0, 32.0))).on_hover_text("Copia lo de abajo y el detalle técnico: valores en bruto, calibración y mensajes con el volante. No incluye nada personal").clicked() {
                        ui.ctx().copy_text(p.informe(a, g, &volantes::registro()));
                        self.vol.copiado = Some(ahora);
                    }
                    empezar = ui.button("Repetir la prueba").clicked();
                    cerrar = ui.button("Cerrar").clicked();
                    if self.vol.copiado.is_some_and(|t| t.elapsed().as_secs() < 3) {
                        ui.colored_label(tema().bien, "Copiado: pégalo en un mensaje");
                    }
                });
                ui.add_space(4.0);
                suave(ui, t.trim_end());
            }
            Some(p) => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
                let de = if a.ajuste == Ajuste::No { 3 } else { 4 };
                let que = match p.fase {
                    Fase::Quieto => format!("1 de {de}: no toques nada…"),
                    Fase::Mover => format!("2 de {de}: pisa cada pedal a fondo un par de veces, gira el volante de tope a tope y aprieta los botones y cambios."),
                    Fase::Soltar => format!("3 de {de}: suelta todo y no toques nada…"),
                    Fase::Avisar => format!("4 de {de}: el volante dará un tirón suave a cada lado en {}. Apoya las manos sin apretar.", p.falta(ahora)),
                    Fase::Fuerza => format!("4 de {de}: probando la fuerza…"),
                    _ => "¿Sentiste los tirones, uno hacia cada lado?".into(),
                };
                ui.colored_label(tema().pluma, que);
                ui.horizontal(|ui| {
                    terminar = p.fase == Fase::Mover && ui.button("Ya moví todo").clicked();
                    saltar = p.fase == Fase::Avisar && ui.button("Saltar este paso").clicked();
                    if p.fase == Fase::Preguntar {
                        for (n, s) in [("Los dos", Sentido::LosDos), ("Uno solo", Sentido::Uno), ("Ninguno", Sentido::Ninguno)] {
                            if ui.button(n).clicked() {
                                sentido = Some(s);
                            }
                        }
                    }
                    cerrar = ui.button("Cancelar").clicked();
                });
            }
        }
        let mut v = self.volantes.vista.lock().unwrap();
        if empezar {
            v.prueba = Some(Prueba::nueva(a, ahora));
            self.volantes.enviar(Orden::Consultar(a.ruta.clone()));
            self.vol.aprende = None;
        } else if cerrar {
            v.prueba = None;
        } else if let Some(p) = v.prueba.as_mut().filter(|p| p.ruta == a.ruta) {
            if terminar {
                p.terminar(ahora);
            }
            if saltar {
                p.saltar(ahora);
            }
            if let Some(s) = sentido {
                p.sintio(s, ahora);
            }
        }
    }

    fn aprender(&mut self, l: &[Aparato]) {
        if self.vol.aprende.is_none() {
            let mut cambio = false;
            for a in l {
                cambio |= self.cfg.volantes.get_mut(&a.clave).is_some_and(|g| g.corregir(&a.ejes));
            }
            if cambio {
                self.guardar_cfg();
            }
        }
        let listo = match &mut self.vol.aprende {
            None => return,
            Some(Aprende::Pedal(r, p, x)) => l.iter().find(|a| a.ruta == *r).map(|a| {
                x.mirar(&a.ejes, Instant::now()).map(|v| {
                    let g = self.cfg.volantes.entry(a.clave.clone()).or_default();
                    // Un eje es un solo pedal.
                    g.pedales.retain(|_, o| o.eje != v.eje);
                    g.pedales.insert(*p, v);
                })
            }),
            Some(Aprende::Reposo(r, x)) => l.iter().find(|a| a.ruta == *r).map(|a| {
                x.mirar(&a.ejes, Instant::now()).map(|v| self.cfg.volantes.entry(a.clave.clone()).or_default().pedales.extend(v))
            }),
            Some(Aprende::Marcha(r, m, antes)) => l.iter().find(|a| a.ruta == *r).map(|a| {
                let nuevo = a.apretados.iter().find(|b| !antes.contains(b)).copied();
                antes.retain(|b| a.apretados.contains(b));
                nuevo.map(|b| {
                    let g = self.cfg.volantes.entry(a.clave.clone()).or_default();
                    g.marchas.retain(|_, x| *x != b);
                    g.marchas.insert(*m, b);
                })
            }),
        };
        match listo {
            // Se desconectó.
            None => self.vol.aprende = None,
            Some(Some(())) => {
                self.vol.aprende = None;
                self.guardar_cfg();
            }
            Some(None) => {}
        }
    }

    fn aparato(&mut self, ui: &mut Ui, a: &Aparato) {
        let g = self.cfg.volantes.get(&a.clave).cloned().unwrap_or_default();
        let giro = a.giro.or(g.giro).unwrap_or(900);
        tarjeta(ui, &a.nombre, |ui| {
            if a.cerrado {
                ui.colored_label(tema().mal, "Otro programa lo está usando y no se puede leer.");
                return;
            }
            if a.ejes.is_empty() && a.apretados.is_empty() {
                suave(ui, "Mueve o aprieta algo para empezar a verlo.");
            }
            ui.horizontal_top(|ui| {
                let direccion = a.direccion();
                if let Some(e) = direccion {
                    volante(ui, e.1, giro);
                    ui.add_space(14.0);
                }
                if a.tipo != Tipo::Cambios || !g.pedales.is_empty() || !a.ejes.is_empty() {
                    for (p, n) in PEDALES {
                        let pide = match &self.vol.aprende {
                            Some(Aprende::Pedal(r, x, i)) if *r == a.ruta && *x == p => Some(if i.soltado() { "No lo pises" } else { "Písalo" }),
                            _ => None,
                        };
                        if barra(ui, n, g.pedal(p, &a.ejes), pide) {
                            self.vol.aprende = pide.is_none().then(|| Aprende::Pedal(a.ruta.clone(), p, Aprendiz::nuevo(&a.ejes)));
                        }
                    }
                }
                let usados: Vec<_> = g.pedales.values().map(|r| r.eje).collect();
                let sueltos: Vec<_> = a.ejes.iter().filter(|e| Some(**e) != direccion && !usados.contains(&e.0) && e.0 < 0x2_0000).collect();
                if !sueltos.is_empty() {
                    ui.vertical(|ui| {
                        suave(ui, "Ejes sin identificar");
                        for e in sueltos {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(vec2(70.0, 16.0), Layout::left_to_right(Align::Center), |ui| {
                                    ui.set_min_width(70.0);
                                    suave(ui, &volantes::nombre_eje(e.0));
                                });
                                ui.add(ProgressBar::new(e.1).desired_width(120.0).desired_height(8.0).fill(tema().elegido));
                            });
                        }
                    });
                }
            });
            if PEDALES.iter().any(|(p, _)| g.pedal(*p, &a.ejes).is_some()) {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let mide = matches!(&self.vol.aprende, Some(Aprende::Reposo(r, _)) if *r == a.ruta);
                    if ui.add_enabled(!mide, Button::new("Poner en 0 %")).on_hover_text("Mide dónde descansa cada pedal. Solo cambia lo que muestra esta app, no lo que recibe el juego").clicked() {
                        self.vol.aprende = Some(Aprende::Reposo(a.ruta.clone(), Reposo::nuevo(&g, &a.ejes, Instant::now())));
                    }
                    suave(ui, if mide { "Midiendo: no pises ningún pedal…" } else { "Si un pedal suelto no baja a 0 %, suéltalos todos y toca aquí." });
                });
            }
            if a.botones > 0 {
                ui.add_space(6.0);
                self.marchas(ui, a, &g);
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    ui.label("Botones");
                    let hasta = a.botones.min(128).max(a.apretados.last().copied().unwrap_or(0).min(128));
                    for b in 1..=hasta {
                        let si = a.apretados.contains(&b);
                        let (r, _) = ui.allocate_exact_size(vec2(24.0, 20.0), Sense::hover());
                        ui.painter().rect_filled(r, 5, if si { tema().pluma } else { tema().fondo });
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, b, FontId::proportional(10.5), if si { tema().sobre_pluma } else { tema().suave });
                    }
                });
            }
            self.probar_volante(ui, a, &g);
            self.ajustar_volante(ui, a, &g, giro);
        });
    }

    fn marchas(&mut self, ui: &mut Ui, a: &Aparato, g: &Aprendido) {
        ui.horizontal(|ui| {
            ui.label("Cambios");
            for (m, n) in MARCHAS {
                let b = g.marchas.get(&m);
                let puesta = b.is_some_and(|b| a.apretados.contains(b));
                let activo = matches!(&self.vol.aprende, Some(Aprende::Marcha(r, x, _)) if *r == a.ruta && *x == m);
                let t = RichText::new(n).color(if puesta { tema().sobre_pluma } else if b.is_some() { tema().texto } else { tema().suave });
                let mut boton = Button::new(t).min_size(vec2(30.0, 26.0));
                if puesta {
                    boton = boton.fill(tema().pluma);
                }
                if activo {
                    boton = boton.stroke(Stroke::new(2.0, tema().pluma));
                }
                if ui.add(boton).on_hover_text(b.map_or("Toca y pon esta marcha para identificarla".into(), |b| format!("Botón {b}. Toca para cambiarla"))).clicked() {
                    self.vol.aprende = (!activo).then(|| Aprende::Marcha(a.ruta.clone(), m, a.apretados.clone()));
                }
            }
            match &self.vol.aprende {
                Some(Aprende::Marcha(r, ..)) if *r == a.ruta => drop(ui.colored_label(tema().pluma, "Pon la marcha en la palanca…")),
                _ if g.marchas.is_empty() => suave(ui, "Toca una marcha para identificarla"),
                _ => {}
            }
        });
    }

    fn ajustar_volante(&mut self, ui: &mut Ui, a: &Aparato, g: &Aprendido, giro: u16) {
        if a.ajuste == Ajuste::No {
            if a.tipo == Tipo::Volante {
                suave(ui, "El giro y la fuerza de este modelo se cambian con el programa de su marca.");
            }
            return;
        }
        ui.add_space(6.0);
        let mut nuevo = g.clone();
        // Lo que se arrastra vive aparte hasta soltar.
        let deslizar = |ui: &mut Ui, clave: &str, actual: u16, rango: std::ops::RangeInclusive<u16>, paso: u16, unidad: &str| {
            let clave = ui.scope_id().with(clave);
            let mut v = ui.data(|m| m.get_temp::<u16>(clave)).unwrap_or(actual);
            let r = ui.add(Slider::new(&mut v, rango).step_by(paso as f64).suffix(unidad));
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                ui.data_mut(|m| m.remove::<u16>(clave));
                return Some(v);
            }
            if r.dragged() {
                ui.data_mut(|m| m.insert_temp(clave, v));
            }
            None
        };
        if a.ajuste != Ajuste::Centrado {
            fila(ui, "Giro máximo", |ui| {
                let min = if a.ajuste == Ajuste::Hidpp { 180 } else { 40 };
                let mut x = deslizar(ui, "giro", giro, min..=900, 10, "°");
                for r in [270, 360, 540, 900] {
                    if ui.selectable_label(giro == r, format!("{r}°")).clicked() {
                        x = Some(r);
                    }
                }
                if let Some(v) = x {
                    nuevo.giro = Some(v);
                    self.volantes.enviar(Orden::Giro(a.ruta.clone(), v));
                }
                false
            });
        }
        ui.add_space(4.0);
        ui.label(RichText::new("Fuerza del volante (force feedback)").strong());
        if let Some(e) = &a.fallo {
            ui.colored_label(tema().mal, format!("No pude hablar con el volante: {e}. Cierra G HUB y los juegos, y reconéctalo."));
        }
        if let Some(f) = a.fuerza.filter(|_| a.ajuste == Ajuste::Hidpp) {
            fila(ui, "Intensidad general", |ui| {
                if let Some(v) = deslizar(ui, "fuerza", f as u16, 0..=100, 5, " %") {
                    self.volantes.enviar(Orden::Fuerza(a.ruta.clone(), v as u8));
                }
                false
            });
        }
        type Efecto = (&'static str, &'static str, fn(&mut Aprendido) -> &mut Option<u8>, fn(String, u8) -> Orden);
        let efectos: [Efecto; 3] = [
            ("Centrado automático", "Un resorte lo lleva al medio", |g| &mut g.centrado, Orden::Centrado),
            ("Amortiguación", "Frena más cuanto más rápido giras", |g| &mut g.amortiguacion, Orden::Amortiguacion),
            ("Fricción", "Peso parejo al girar", |g| &mut g.friccion, Orden::Friccion),
        ];
        for (n, ayuda, campo, orden) in efectos.into_iter().take(if a.ajuste == Ajuste::Centrado { 1 } else { 3 }) {
            fila(ui, n, |ui| {
                let actual = campo(&mut nuevo).unwrap_or(0) as u16;
                if let Some(v) = deslizar(ui, n, actual, 0..=100, 5, " %") {
                    *campo(&mut nuevo) = Some(v as u8);
                    self.volantes.enviar(orden(a.ruta.clone(), v as u8));
                }
                suave(ui, ayuda);
                false
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Probar la fuerza").on_hover_text("Un tirón suave y corto hacia cada lado. Sostén el volante y cierra el juego antes").clicked() {
                self.volantes.enviar(Orden::Probar(a.ruta.clone()));
            }
            if ui.button("Volver a aplicar").on_hover_text("Envía otra vez el giro y los efectos elegidos").clicked() {
                if a.ajuste != Ajuste::Centrado && let Some(v) = nuevo.giro {
                    self.volantes.enviar(Orden::Giro(a.ruta.clone(), v));
                }
                for (_, _, campo, orden) in efectos {
                    if let Some(v) = *campo(&mut nuevo) {
                        self.volantes.enviar(orden(a.ruta.clone(), v));
                    }
                }
            }
            if ui.button("Quitar las fuerzas").on_hover_text("Apaga el centrado, la amortiguación, la fricción y cualquier efecto que haya quedado puesto").clicked() {
                (nuevo.centrado, nuevo.amortiguacion, nuevo.friccion) = (None, None, None);
                self.volantes.enviar(Orden::Soltar(a.ruta.clone()));
            }
        });
        if a.ajuste != Ajuste::Hidpp {
            suave(ui, "Este modelo no guarda una intensidad general: se elige en cada juego o en G HUB.");
        }
        suave(ui, "El volante olvida estos ajustes al desconectarse. Cada juego pone su propia fuerza, y puede cambiarlos o quitarlos, igual que G HUB si está abierto.");
        if nuevo != *g {
            self.cfg.volantes.insert(a.clave.clone(), nuevo);
            self.guardar_cfg();
        }
    }
}
