//! Página de volantes, pedales y cambios.

use super::*;
use crate::volantes::{self, Ajuste, Aparato, Aprendido, Aprendiz, EJE_X, Orden, PEDALES, Pedal, Tipo};

/// Lo que se está identificando, y en qué aparato.
enum Aprende {
    Pedal(String, Pedal, Aprendiz),
    Marcha(String, u8, Vec<u16>),
}

#[derive(Default)]
pub struct Pagina {
    aprende: Option<Aprende>,
    /// Mostrar también mandos y joysticks.
    otros: bool,
}

const MARCHAS: [(u8, &str); 10] = [(0, "R"), (1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5"), (6, "6"), (7, "7"), (8, "−"), (9, "+")];

fn barra(ui: &mut Ui, titulo: &str, v: Option<f32>, activo: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(84.0, 150.0), Sense::click());
    let caja = Rect::from_min_max(r.min + vec2(22.0, 0.0), pos2(r.right() - 22.0, r.bottom() - 40.0));
    let borde = if activo { Stroke::new(2.0, tema().pluma) } else { Stroke::new(1.0, if resp.hovered() { tema().suave } else { tema().borde }) };
    ui.painter().rect(caja, 5, tema().fondo, borde, StrokeKind::Inside);
    if let Some(v) = v {
        let alto = (caja.height() - 6.0) * v;
        ui.painter().rect_filled(Rect::from_min_max(pos2(caja.left() + 3.0, caja.bottom() - 3.0 - alto), caja.max - vec2(3.0, 3.0)), 3, tema().pluma);
    }
    let abajo = if activo { "Písalo".into() } else { v.map_or("Identificar".into(), |v| format!("{:.0} %", v * 100.0)) };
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
        let (l, buscado, error) = {
            let v = self.volantes.vista.lock().unwrap();
            (v.lista.clone(), v.buscado, v.error.clone())
        };
        self.aprender(&l);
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
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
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
    }

    fn aprender(&mut self, l: &[Aparato]) {
        let listo = match &mut self.vol.aprende {
            None => return,
            Some(Aprende::Pedal(r, p, x)) => l.iter().find(|a| a.ruta == *r).map(|a| {
                x.mirar(&a.ejes).map(|v| {
                    let g = self.cfg.volantes.entry(a.clave.clone()).or_default();
                    // Un eje es un solo pedal.
                    g.pedales.retain(|_, o| o.eje != v.eje);
                    g.pedales.insert(*p, v);
                })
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
                let direccion = a.ejes.iter().find(|e| e.0 == 0x2_00C8).or(a.ejes.iter().find(|e| e.0 == EJE_X && a.tipo == Tipo::Volante));
                if let Some(e) = direccion {
                    volante(ui, e.1, giro);
                    ui.add_space(14.0);
                }
                if a.tipo != Tipo::Cambios || !g.pedales.is_empty() || !a.ejes.is_empty() {
                    for (p, n) in PEDALES {
                        let activo = matches!(&self.vol.aprende, Some(Aprende::Pedal(r, x, _)) if *r == a.ruta && *x == p);
                        if barra(ui, n, g.pedal(p, &a.ejes), activo) {
                            self.vol.aprende = (!activo).then(|| Aprende::Pedal(a.ruta.clone(), p, Aprendiz::nuevo(&a.ejes)));
                        }
                    }
                }
                let usados: Vec<_> = g.pedales.values().map(|r| r.eje).collect();
                let sueltos: Vec<_> = a.ejes.iter().filter(|e| Some(*e) != direccion && !usados.contains(&e.0) && e.0 < 0x2_0000).collect();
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
        if a.ajuste == Ajuste::Hidpp {
            if let Some(f) = a.fuerza {
                fila(ui, "Fuerza", |ui| {
                    if let Some(v) = deslizar(ui, "fuerza", f as u16, 0..=100, 5, " %") {
                        self.volantes.enviar(Orden::Fuerza(a.ruta.clone(), v as u8));
                    }
                    false
                });
            }
        } else {
            fila(ui, "Centrado automático", |ui| {
                if let Some(v) = deslizar(ui, "centrado", g.centrado.unwrap_or(0) as u16, 0..=100, 5, " %") {
                    nuevo.centrado = Some(v as u8);
                    self.volantes.enviar(Orden::Centrado(a.ruta.clone(), v as u8));
                }
                false
            });
        }
        suave(ui, "El volante lo olvida al desconectarse. Si G HUB está abierto, puede volver a poner sus valores; algunos juegos también.");
        if nuevo != *g {
            self.cfg.volantes.insert(a.clave.clone(), nuevo);
            self.guardar_cfg();
        }
    }
}
