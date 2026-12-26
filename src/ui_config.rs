//! Página de configuración: temas, inicio y actualizaciones.

use super::*;
use crate::actualizar::{Estado, VERSION};

impl App {
    fn cambiar_tema(&mut self, ctx: &Context, clave: &str) {
        crate::tema::elegir(Some(clave));
        self.cfg.tema = Some(clave.into());
        self.guardar_cfg();
        self.arte = Arte::cargar(ctx);
        estilo(ctx);
    }

    pub(super) fn configuracion(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("Configuración").size(20.0).strong());
        ui.add_space(8.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if self.muestras.is_empty() {
                self.muestras = crate::tema::TEMAS.iter().map(|t| (t, t.muestra(ui.ctx()))).collect();
            }
            let mut poner = None;
            tarjeta(ui, "Tema", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
                    for (t, m) in &self.muestras {
                        let (r, resp) = ui.allocate_exact_size(vec2(160.0, 176.0), Sense::click());
                        let puesto = tema().clave == t.clave;
                        let borde = if puesto { Stroke::new(3.0, tema().pluma) } else { Stroke::new(1.0, if resp.hovered() { tema().suave } else { t.borde }) };
                        let p = ui.painter();
                        p.rect(r, 10, t.fondo, borde, StrokeKind::Inside);
                        let caja = Rect::from_min_max(r.min + vec2(12.0, 10.0), r.max - vec2(12.0, 52.0));
                        let s = m.resolution_vec2();
                        let s = s * (caja.width() / s.x).min(caja.height() / s.y);
                        p.image(m.id(), Rect::from_center_size(caja.center(), s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        p.text(pos2(r.center().x, r.bottom() - 36.0), Align2::CENTER_CENTER, t.nombre, FontId::proportional(13.5), t.texto);
                        for (i, c) in [t.panel, t.elegido, t.pluma, t.flecha].into_iter().enumerate() {
                            p.circle(pos2(r.center().x + (i as f32 - 1.5) * 18.0, r.bottom() - 16.0), 6.0, c, Stroke::new(1.0, t.borde));
                        }
                        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, puesto, t.nombre));
                        if resp.clicked() && !puesto {
                            poner = Some(t.clave);
                        }
                    }
                });
            });
            if let Some(c) = poner {
                self.cambiar_tema(ui.ctx(), c);
            }
            tarjeta(ui, "Actualizaciones", |ui| self.actualizaciones(ui));
            tarjeta(ui, "Inicio", |ui| {
                ui.horizontal(|ui| {
                    let mut si = !self.cfg.sin_entrada;
                    if ui.checkbox(&mut si, "Animación al abrir").changed() {
                        self.cfg.sin_entrada = !si;
                        self.guardar_cfg();
                    }
                    if ui.button("Ver").clicked() {
                        self.entrada = Some(crate::entrada::Entrada::nueva(ui.ctx(), None));
                    }
                });
                self.con_windows(ui);
                suave(ui, "Al prender el PC aplica tu perfil de cámara, el mouse y las teclas, sin abrir la ventana.");
            });
        });
    }

    fn actualizaciones(&mut self, ui: &mut Ui) {
        let e = self.actualizar.estado.lock().unwrap().clone();
        let ocupado = matches!(e, Estado::Buscando | Estado::Bajando(_) | Estado::Lista);
        let mut buscar = false;
        ui.horizontal(|ui| {
            ui.label(format!("Versión {VERSION}"));
            buscar = ui.add_enabled(!ocupado, Button::new("Buscar ahora")).clicked();
            match &e {
                Estado::Nada | Estado::Hay(_) | Estado::Bajando(_) | Estado::Lista => {}
                Estado::Buscando => suave(ui, "Buscando…"),
                Estado::AlDia => drop(ui.colored_label(tema().bien, "Tienes la última")),
                Estado::SinVersiones => suave(ui, "Todavía no hay versiones publicadas"),
                Estado::Falla(t) => drop(ui.colored_label(tema().mal, t)),
            }
        });
        if buscar && !self.simulado {
            let c = ui.ctx().clone();
            self.actualizar.buscar(move || c.request_repaint());
        }
        self.oferta(ui, &e);
        let mut si = !self.cfg.no_buscar;
        if ui.checkbox(&mut si, "Buscar cada vez que se abre").changed() {
            self.cfg.no_buscar = !si;
            self.guardar_cfg();
        }
    }

    /// Versión nueva, descarga y cierre. También se ve arriba de cualquier página.
    pub(super) fn oferta(&mut self, ui: &mut Ui, e: &Estado) {
        match e {
            Estado::Hay(n) => {
                ui.horizontal(|ui| {
                    ui.colored_label(tema().pluma, format!("Hay una versión nueva: {}", n.version));
                    if ui.add(principal("Actualizar")).on_hover_text("Descarga, comprueba y reemplaza el programa. Tu configuración queda igual").clicked() && !self.simulado {
                        let c = ui.ctx().clone();
                        self.actualizar.instalar(n.clone(), move || c.request_repaint());
                    }
                });
                if self.pagina == Pagina::Configuracion && !n.notas.trim().is_empty() {
                    ScrollArea::vertical().id_salt("notas").max_height(120.0).auto_shrink([false, true]).show(ui, |ui| suave(ui, n.notas.trim()));
                }
            }
            Estado::Bajando(p) => {
                ui.horizontal(|ui| {
                    ui.label("Descargando la versión nueva");
                    ui.add(ProgressBar::new(*p as f32 / 100.0).desired_width(220.0).fill(tema().elegido).text(format!("{p} %")));
                });
            }
            Estado::Lista => {
                ui.horizontal(|ui| {
                    ui.colored_label(tema().bien, "La versión nueva está lista.");
                    if ui.add(principal("Reiniciar")).clicked() {
                        REINICIAR.store(true, std::sync::atomic::Ordering::SeqCst);
                        ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                    }
                });
            }
            _ => {}
        }
    }
}
