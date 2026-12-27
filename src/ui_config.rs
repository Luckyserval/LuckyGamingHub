//! Página de configuración: temas, inicio y actualizaciones.

use super::*;
use crate::actualizar::{Estado, VERSION};

impl App {
    fn cambiar_tema(&mut self, ctx: &Context, clave: &str) {
        crate::tema::elegir(Some(clave), &self.cfg.personal);
        self.cfg.tema = Some(clave.into());
        self.guardar_cfg();
        self.arte = Arte::cargar(ctx, &self.cfg.personal);
        estilo(ctx);
    }

    /// Colores, botones, fondo y dibujos del tema propio.
    fn personalizar(&mut self, ui: &mut Ui) {
        let mut p = self.cfg.personal.clone();
        let antes = p.clone();
        tarjeta(ui, "Tu tema", |ui| {
            fila(ui, "Partir de los colores de", |ui| {
                ComboBox::from_id_salt("partir").width(200.0).selected_text("Elegir un tema").show_ui(ui, |ui| {
                    for t in crate::tema::TEMAS.iter() {
                        if ui.selectable_label(false, t.nombre).clicked() {
                            p.copiar(t);
                        }
                    }
                });
                if ui.button("Colores neutros").clicked() {
                    p = Personal { paisaje: p.paisaje.clone(), dibujos: p.dibujos.clone(), sombra: p.sombra, ..Default::default() };
                }
                false
            });
            ui.add_space(6.0);
            let colores: [(&str, &mut [u8; 3], &str); 11] = [
                ("Fondo", &mut p.fondo, "Detrás de todo"),
                ("Tarjetas y menú", &mut p.panel, "Los recuadros y la columna de la izquierda"),
                ("Bordes", &mut p.borde, "Las líneas de los recuadros"),
                ("Texto", &mut p.texto, "Todo lo que se lee"),
                ("Texto suave", &mut p.suave, "Aclaraciones y datos"),
                ("Principal", &mut p.pluma, "Botones importantes, curvas y avisos"),
                ("Botones", &mut p.boton, "Botones comunes, listas y casillas"),
                ("Elegido", &mut p.elegido, "La página actual y las opciones marcadas"),
                ("Segundo color", &mut p.flecha, "Puntos del ecualizador y nivel al límite"),
                ("Bien", &mut p.bien, "Conectado, batería"),
                ("Problemas", &mut p.mal, "Errores y batería baja"),
            ];
            Grid::new("colores").num_columns(4).spacing(vec2(12.0, 8.0)).show(ui, |ui| {
                for (i, (n, c, ayuda)) in colores.into_iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.set_min_width(170.0);
                        ui.color_edit_button_srgb(c).on_hover_text(ayuda);
                        ui.label(n).on_hover_text(ayuda);
                    });
                    if i % 4 == 3 {
                        ui.end_row();
                    }
                }
            });
            let mal = p.cuesta_leer();
            if !mal.is_empty() {
                ui.colored_label(tema().mal, format!("Con estos colores cuesta leer {}.", mal.join(", ")));
            }
            ui.add_space(8.0);
            fila(ui, "Fondo de la ventana", |ui| {
                let actual = match &p.paisaje {
                    Paisaje::Liso => "Un solo color".to_string(),
                    Paisaje::De(c) => crate::tema::TEMAS.iter().find(|t| t.clave == c).map_or("Un solo color".into(), |t| format!("Paisaje: {}", t.nombre)),
                    Paisaje::Imagen(r) => r.file_name().unwrap_or_default().to_string_lossy().into(),
                };
                ComboBox::from_id_salt("paisaje").width(230.0).truncate().selected_text(actual).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.paisaje, Paisaje::Liso, "Un solo color");
                    for t in crate::tema::TEMAS.iter() {
                        ui.selectable_value(&mut p.paisaje, Paisaje::De(t.clave.into()), format!("Paisaje: {}", t.nombre));
                    }
                });
                if ui.button("Usar una imagen mía…").clicked()
                    && let Some(r) = rfd::FileDialog::new().set_title("Imagen para el fondo").add_filter("Imágenes", &["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "heic"]).pick_file()
                {
                    p.paisaje = Paisaje::Imagen(r);
                }
                false
            });
            if let Some(e) = &self.arte.error {
                ui.colored_label(tema().mal, e);
            }
            if p.paisaje != Paisaje::Liso {
                fila(ui, "Oscurecer la imagen", |ui| ui.add(Slider::new(&mut p.sombra, 0..=95).suffix(" %")).on_hover_text("La cubre con el color de fondo para que el texto se lea").changed());
            }
            fila(ui, "Dibujos", |ui| {
                let actual = p.dibujos.as_deref().and_then(|c| crate::tema::TEMAS.iter().find(|t| t.clave == c)).map_or("Ninguno", |t| t.nombre);
                ComboBox::from_id_salt("dibujos").width(230.0).selected_text(actual).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.dibujos, None, "Ninguno");
                    for t in crate::tema::TEMAS.iter() {
                        ui.selectable_value(&mut p.dibujos, Some(t.clave.into()), t.nombre);
                    }
                });
                false
            });
        });
        if p == antes {
            return;
        }
        let otra = p.paisaje != antes.paisaje || p.dibujos != antes.dibujos;
        self.cfg.personal = p;
        crate::tema::elegir(Some(PERSONAL), &self.cfg.personal);
        estilo(ui.ctx());
        if otra {
            self.arte = Arte::cargar(ui.ctx(), &self.cfg.personal);
        } else {
            self.arte.velar(self.cfg.personal.sombra);
        }
        self.pendiente = true;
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
                    let propio = crate::tema::personalizado(&self.cfg.personal);
                    for (t, m) in self.muestras.iter().map(|(t, m)| (*t, m)).chain([(&propio, &None)]) {
                        let (r, resp) = ui.allocate_exact_size(vec2(160.0, 176.0), Sense::click());
                        let puesto = tema().clave == t.clave;
                        let borde = if puesto { Stroke::new(3.0, tema().pluma) } else { Stroke::new(1.0, if resp.hovered() { tema().suave } else { t.borde }) };
                        let p = ui.painter();
                        p.rect(r, 10, t.fondo, borde, StrokeKind::Inside);
                        let caja = Rect::from_min_max(r.min + vec2(12.0, 10.0), r.max - vec2(12.0, 52.0));
                        if let Some(m) = m {
                            let s = m.resolution_vec2();
                            let s = s * (caja.width() / s.x).min(caja.height() / s.y);
                            p.image(m.id(), Rect::from_center_size(caja.center(), s), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        } else {
                            // Una ventana en miniatura con los colores elegidos.
                            let c = caja.shrink2(vec2(6.0, 14.0));
                            p.rect(c, 6, t.panel, Stroke::new(1.0, t.borde), StrokeKind::Inside);
                            for (i, (color, ancho)) in [(t.texto, 0.55), (t.suave, 0.8), (t.boton, 0.45), (t.pluma, 0.6)].into_iter().enumerate() {
                                let y = c.top() + 12.0 + i as f32 * 18.0;
                                p.rect_filled(Rect::from_min_size(pos2(c.left() + 12.0, y), vec2((c.width() - 24.0) * ancho, if i < 2 { 5.0 } else { 11.0 })), 3, color);
                            }
                        }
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
            if tema().clave == PERSONAL {
                self.personalizar(ui);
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
                suave(ui, "Al prender el PC aplica tu perfil de cámara, el mouse, las teclas y la tableta, sin abrir la ventana.");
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
