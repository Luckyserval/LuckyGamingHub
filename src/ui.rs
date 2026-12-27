use crate::actualizar::{Control as Actualizar, Estado as EstadoVersion};
use crate::a50::{self, Ajustes, Nivel, Orden as OA, Preset};
use crate::acciones::{ATAJOS, Accion};
use crate::audio::{self, Opcion, Orden as OS};
use crate::camara::{self, DEFS, Grupo, Orden as OC};
use crate::config::{self, Config};
use crate::energia::{self, AJUSTES, CPU_MAX, CPU_MIN, Energia};
use crate::eq;
use crate::tema::*;
use crate::{auriculares, raton, razer, tabletas, teclas, volantes};
use eframe::egui::*;

#[path = "ui_teclado.rs"]
mod teclado;
#[path = "ui_config.rs"]
mod ui_config;
#[path = "ui_tabletas.rs"]
mod ui_tabletas;
#[path = "ui_volantes.rs"]
mod ui_volantes;

#[derive(PartialEq, Clone, Copy)]
pub enum Pagina {
    Camara,
    Ecualizador,
    Microfono,
    Mezcla,
    Base,
    Raton,
    Teclado,
    Auriculares,
    /// De los que no son A50: volumen y micrófono, y batería y voz propia.
    Sonido,
    Estado,
    Volantes,
    Tabletas,
    Audio,
    Configuracion,
}

/// Al cerrar, volver a abrir el programa: se acaba de actualizar.
pub static REINICIAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub struct App {
    entrada: Option<crate::entrada::Entrada>,
    actualizar: Actualizar,
    /// Dibujos chicos de los temas, para elegirlos.
    muestras: Vec<(&'static Tema, Option<TextureHandle>)>,
    pagina: Pagina,
    cam: camara::Control,
    a50: a50::Control,
    audio: audio::Control,
    audio_visible: bool,
    raton: raton::Control,
    razer: razer::Control,
    auriculares: auriculares::Control,
    /// El que se está viendo, si no son los A50.
    auricular: String,
    motor: teclas::Control,
    volantes: volantes::Control,
    vol: ui_volantes::Pagina,
    tabletas: tabletas::Control,
    tab: ui_tabletas::Pagina,
    tabletas_activas: bool,
    /// Falta guardar algo que se está arrastrando.
    pendiente: bool,
    con_foco: bool,
    volantes_activos: bool,
    tec: teclado::Pagina,
    /// Botón del mouse que espera su combinación de teclas.
    grabando: Option<u8>,
    energia: Energia,
    energia_leida: std::time::Instant,
    menu_energia: bool,
    simulado: bool,
    cfg: Config,
    inicio: bool,
    arte: Arte,
    textura: Option<TextureHandle>,
    quiere_ver: bool,
    /// Modelo de la cámara que se está manejando.
    modelo: String,
    nombre_perfil: String,
    /// Nombre de preset a medio escribir: (número, texto).
    nombre_eq: Option<(u8, String)>,
    aviso: Option<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, simulado: bool) -> Self {
        teclas::soltar_crudo();
        let mut cfg = Config::leer();
        if simulado && let Some(t) = std::env::args().nth(3) {
            crate::tema::elegir(Some(&t), &cfg.personal);
        }
        estilo(&cc.egui_ctx);
        let avisar = || {
            let c = cc.egui_ctx.clone();
            move || c.request_repaint()
        };
        let cual = std::env::args().nth(2).filter(|_| simulado);
        if cual.as_deref() == Some("macros") {
            use teclas::{Macro, Paso, Repetir};
            let paso = |tecla, abajo, espera| Paso { tecla, abajo, espera };
            cfg.teclado.macros = vec![Macro { nombre: "Saludo".into(), pasos: vec![paso(0xA0, true, 0), paso(0x48, true, 40), paso(0x48, false, 60), paso(0xA0, false, 20), paso(0x4F, true, 90), paso(0x4F, false, 70)], repetir: Repetir::UnaVez }];
            cfg.teclado.teclas.insert(0x3A, Accion::Macro("Saludo".into()));
        }
        // Va antes que el mouse: sus botones también pueden usar macros.
        let motor = if simulado { teclas::Control::simulado(&cfg.teclado) } else { teclas::Control::iniciar(&cfg.teclado, avisar()) };
        let cam = if cual.as_deref() == Some("camaras") { camara::Control::simulado() } else { camara::Control::iniciar(cfg.perfiles_iniciales(), cfg.camara.clone(), avisar()) };
        let a50 = if simulado { a50::Control::simulado(avisar()) } else { a50::Control::iniciar(avisar()) };
        if cfg.conectar_a50 && !simulado {
            a50.conectar();
        }
        let actualizar = Actualizar::nuevo(if cual.as_deref() == Some("configuracion") { EstadoVersion::AlDia } else { EstadoVersion::Nada });
        if !simulado && !cfg.no_buscar {
            actualizar.buscar(avisar());
        }
        // En las pruebas: `--simular-a50 entrada <tema> <segundos>`.
        let fijo = if simulado { std::env::args().nth(4).and_then(|t| t.parse().ok()) } else { None };
        let entrada = (if simulado { cual.as_deref() == Some("entrada") } else { !cfg.sin_entrada }).then(|| crate::entrada::Entrada::nueva(&cc.egui_ctx, fijo));
        let arte = Arte::cargar(&cc.egui_ctx, &cfg.personal);
        Self {
            entrada,
            actualizar,
            muestras: Vec::new(),
            // Segundo argumento del modo simulado: página inicial, para revisar la interfaz.
            pagina: match std::env::args().nth(2).as_deref().filter(|_| simulado) {
                Some("eq") => Pagina::Ecualizador,
                Some("mic") => Pagina::Microfono,
                Some("audio") => Pagina::Audio,
                Some("opciones") => {
                    cc.egui_ctx.data_mut(|m| m.insert_temp(Id::unique("todas_abiertas"), true));
                    Pagina::Audio
                }
                Some("raton" | "razer") => Pagina::Raton,
                Some("teclado" | "macros" | "calor" | "velocidad") => Pagina::Teclado,
                Some("auriculares") => Pagina::Auriculares,
                Some("estado") => Pagina::Estado,
                Some("sonido") => Pagina::Sonido,
                Some("volantes") => Pagina::Volantes,
                Some("tabletas") => Pagina::Tabletas,
                Some("configuracion" | "colores") => Pagina::Configuracion,
                Some("mezcla") => Pagina::Mezcla,
                Some("base" | "conectar") => Pagina::Base,
                _ => Pagina::Camara,
            },
            cam,
            a50,
            audio: audio::Control::iniciar(avisar()),
            audio_visible: false,
            razer: if simulado { razer::Control::simulado(cual.as_deref() == Some("razer") || cual.as_deref() == Some("teclado")) } else { razer::Control::iniciar(avisar()) },
            auriculares: if simulado { auriculares::Control::simulado(matches!(cual.as_deref(), Some("auriculares" | "estado" | "sonido"))) } else { auriculares::Control::iniciar(avisar()) },
            auricular: if simulado { "Logitech G733".into() } else { String::new() },
            motor,
            volantes: if simulado { volantes::Control::simulado(cual.as_deref() == Some("volantes")) } else { volantes::Control::iniciar(avisar()) },
            vol: Default::default(),
            tabletas: if simulado { tabletas::Control::simulado(cual.as_deref() == Some("tabletas")) } else { tabletas::Control::iniciar(cfg.tabletas.clone(), avisar()) },
            tab: Default::default(),
            tabletas_activas: false,
            pendiente: false,
            con_foco: true,
            volantes_activos: false,
            tec: teclado::Pagina::nueva(cual.as_deref()),
            raton: if simulado { raton::Control::simulado(cual.as_deref() != Some("razer")) } else { raton::Control::iniciar(cfg.raton.clone(), avisar()) },
            grabando: None,
            energia: Energia::leer(),
            energia_leida: std::time::Instant::now(),
            menu_energia: simulado && std::env::args().nth(2).as_deref() == Some("energia"),
            simulado,
            cfg,
            inicio: config::inicia_con_windows(),
            arte,
            textura: None,
            quiere_ver: false,
            modelo: String::new(),
            nombre_perfil: String::new(),
            nombre_eq: None,
            aviso: None,
        }
    }

    fn guardar_cfg(&mut self) {
        if self.simulado {
            return;
        }
        if let Err(e) = self.cfg.guardar() {
            self.aviso = Some(format!("No se pudo guardar la configuración: {e}"));
        }
    }

    fn formato(&self, f: &[camara::Formato]) -> Option<camara::Formato> {
        self.cfg.camaras.get(&self.modelo).and_then(|c| c.formato).filter(|x| f.contains(x)).or_else(|| camara::formato_inicial(f))
    }

    /// Lo guardado para la cámara actual.
    fn webcam(&mut self) -> &mut config::Webcam {
        self.cfg.camaras.entry(self.modelo.clone()).or_default()
    }

    // ---------- Cámara ----------

    fn pagina_camara(&mut self, ui: &mut Ui) {
        let (conectada, mut props, formatos, viendo, error, fps) = {
            let v = self.cam.vista.lock().unwrap();
            (v.conectada, v.props.clone(), v.formatos.clone(), v.viendo, v.error.clone(), v.fps)
        };
        let (camaras, dato) = {
            let v = self.cam.vista.lock().unwrap();
            (v.camaras.clone(), v.actual.clone())
        };
        if let Some(d) = &dato {
            self.modelo.clone_from(&d.modelo);
        }
        let mut ordenes = Vec::new();
        let actual = self.formato(&formatos);
        let mut espejo = self.cfg.camaras.get(&self.modelo).is_some_and(|c| c.espejo);

        Panel::right("controles").exact_size(370.0).resizable(false).show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin { left: 18, ..Default::default() }))
            .show(ui, |ui| {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    if props.is_empty() {
                        ui.add_space(8.0);
                        suave(ui, match (conectada, viendo) {
                            (true, false) => "Leyendo los controles…",
                            (true, true) => "Esta cámara no informa controles.",
                            _ => "Conecta una cámara USB para ver sus controles: Razer, Logitech, Redragon o de otra marca.",
                        });
                        return;
                    }
                    self.perfiles(ui, &props, &mut ordenes);
                    for (g, titulo) in [(Grupo::Imagen, "Imagen"), (Grupo::Color, "Color"), (Grupo::Lente, "Exposición y encuadre")] {
                        if props.iter().any(|p| DEFS[p.def].grupo == g) {
                            tarjeta(ui, titulo, |ui| {
                                for p in props.iter_mut().filter(|p| DEFS[p.def].grupo == g) {
                                    if control(ui, p) {
                                        ordenes.push(OC::Poner(p.def, p.valor, p.auto));
                                    }
                                }
                            });
                        }
                    }
                    if ui.button("Restablecer valores de fábrica").clicked() {
                        ordenes.push(OC::Defecto);
                    }
                    ui.add_space(6.0);
                    if self.modelo == camara::KIYO {
                        suave(ui, "El brillo del aro de luz solo se regula girando el anillo de la cámara.");
                    }
                    ui.add_space(12.0);
                });
            });

        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            if let (Some(d), true) = (&dato, camaras.len() > 1) {
                let mut elegida = d.enlace.clone();
                ComboBox::from_id_salt("camara").width(330.0).truncate().selected_text(&d.nombre).show_ui(ui, |ui| {
                    for c in &camaras {
                        ui.selectable_value(&mut elegida, c.enlace.clone(), &c.nombre);
                    }
                });
                if elegida != d.enlace {
                    self.quiere_ver = false;
                    self.cfg.camara = Some(elegida.clone());
                    self.guardar_cfg();
                    ordenes.push(OC::Elegir(elegida));
                }
                ui.add_space(6.0);
            } else if let Some(d) = &dato {
                ui.label(RichText::new(&d.nombre).strong());
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                let texto = if self.quiere_ver { "Detener vista previa" } else { "Ver cámara" };
                if ui.add_enabled(conectada, principal(texto)).clicked() {
                    self.quiere_ver = !self.quiere_ver;
                    self.sincronizar_video(&mut ordenes, actual, viendo);
                }
                if let Some(mut f) = actual {
                    let rotulo = |f: &camara::Formato| format!("{} × {} a {} fps", f.ancho, f.alto, f.fps);
                    ComboBox::from_id_salt("formato").width(190.0).selected_text(rotulo(&f)).show_ui(ui, |ui| {
                        for x in &formatos {
                            if ui.selectable_value(&mut f, *x, rotulo(x)).changed() {
                                self.webcam().formato = Some(*x);
                                self.guardar_cfg();
                                if self.quiere_ver {
                                    ordenes.push(OC::Ver(*x));
                                }
                            }
                        }
                    });
                }
                if ui.checkbox(&mut espejo, "Espejo").changed() {
                    self.webcam().espejo = espejo;
                    self.guardar_cfg();
                }
                if viendo && fps > 0.0 {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| suave(ui, &format!("{fps:.0} fps")));
                }
            });
            ui.add_space(8.0);
            let caja = ui.available_rect_before_wrap();
            let caja = Rect::from_min_size(caja.min, vec2(caja.width(), caja.height().min(caja.width() * 0.5625)));
            ui.painter().rect(caja, 8, Color32::BLACK, Stroke::new(1.0, tema().borde), StrokeKind::Inside);
            match (&self.textura, viendo) {
                (Some(t), true) => {
                    let s = t.resolution_vec2();
                    let r = Rect::from_center_size(caja.center(), s * (caja.width() / s.x).min(caja.height() / s.y));
                    let (a, b) = if espejo { (1.0, 0.0) } else { (0.0, 1.0) };
                    ui.painter().image(t.id(), r, Rect { min: pos2(a, 0.0), max: pos2(b, 1.0) }, Color32::WHITE);
                }
                _ => {
                    let t = match (&error, conectada, self.quiere_ver) {
                        (Some(e), ..) => e.as_str(),
                        (_, false, _) => "No se encuentra ninguna cámara USB",
                        (_, _, true) => "Abriendo la cámara…",
                        _ => "La cámara está apagada. Los controles también funcionan mientras la usa otro programa.",
                    };
                    self.arte.camara_apagada(ui, caja);
                    // El texto va en una franja oscura para que se lea sobre el dibujo.
                    let g = ui.painter().layout(t.to_string(), FontId::proportional(14.5), tema().texto, caja.width() - 40.0);
                    let franja = Rect::from_min_max(pos2(caja.left() + 1.0, caja.bottom() - g.size().y - 25.0), caja.max - vec2(1.0, 1.0));
                    ui.painter().rect_filled(franja, CornerRadius { sw: 8, se: 8, ..Default::default() }, tema().fondo.gamma_multiply(0.88));
                    ui.painter().galley(franja.min + vec2(16.0, 12.0), g, tema().texto);
                }
            }
        });

        if !ordenes.is_empty() {
            let mut v = self.cam.vista.lock().unwrap();
            v.props = props;
            for o in ordenes {
                self.cam.enviar(&mut v, o);
            }
        }
    }

    fn sincronizar_video(&self, ordenes: &mut Vec<OC>, f: Option<camara::Formato>, viendo: bool) {
        match (self.quiere_ver, f) {
            (true, Some(f)) if !viendo => ordenes.push(OC::Ver(f)),
            (false, _) => ordenes.push(OC::Parar),
            _ => {}
        }
    }

    fn perfiles(&mut self, ui: &mut Ui, props: &[camara::Prop], ordenes: &mut Vec<OC>) {
        tarjeta(ui, "Perfiles", |ui| {
            let mut w = self.cfg.camaras.get(&self.modelo).cloned().unwrap_or_default();
            let mut borrar = None;
            let mut cambio = false;
            for (n, p) in &w.perfiles {
                ui.horizontal(|ui| {
                    if ui.button("Aplicar").clicked() {
                        ordenes.push(OC::Aplicar(p.clone()));
                    }
                    ui.add(Label::new(n).truncate());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Borrar").clicked() {
                            borrar = Some(n.clone());
                        }
                        let mut es = w.predeterminado.as_ref() == Some(n);
                        if ui.checkbox(&mut es, "Al abrir").on_hover_text("Aplicar este perfil cada vez que se abra la app").changed() {
                            w.predeterminado = es.then(|| n.clone());
                            cambio = true;
                        }
                    });
                });
            }
            if let Some(n) = borrar {
                w.perfiles.remove(&n);
                if w.predeterminado.as_ref() == Some(&n) {
                    w.predeterminado = None;
                }
                cambio = true;
            }
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut self.nombre_perfil).hint_text("Nombre, por ejemplo: Noche").desired_width(190.0));
                let n = self.nombre_perfil.trim().to_string();
                let texto = if w.perfiles.contains_key(&n) { "Reemplazar" } else { "Guardar actual" };
                if ui.add_enabled(!n.is_empty(), Button::new(texto)).clicked() {
                    w.perfiles.insert(n, camara::perfil_de(props));
                    self.nombre_perfil.clear();
                    cambio = true;
                }
            });
            let hay = w.predeterminado.is_some() || !self.cfg.perfiles_iniciales().is_empty();
            let r = ui.add_enabled(hay || self.inicio, Checkbox::new(&mut self.inicio, "Aplicarlo también al iniciar Windows"));
            if r.on_disabled_hover_text("Primero marca un perfil con «Al abrir»").changed()
                && let Err(e) = config::iniciar_con_windows(self.inicio)
            {
                self.inicio = !self.inicio;
                self.aviso = Some(format!("No se pudo cambiar el inicio con Windows: {e}"));
            }
            if cambio {
                *self.webcam() = w;
                self.guardar_cfg();
            }
        });
    }

    // ---------- A50 ----------

    fn auriculares(&mut self, ui: &mut Ui) {
        let (activa, conectada, error, estado, ajustes, guardados, guardando, fw) = {
            let v = self.a50.vista.lock().unwrap();
            (v.activa, v.conectada, v.error.clone(), v.estado.clone(), v.ajustes.clone(), v.guardados.clone(), v.guardando, (v.fw_base.clone(), v.fw_auriculares.clone()))
        };
        let ver_conexion = self.simulado && std::env::args().nth(2).as_deref() == Some("conectar");
        let (activa, ajustes) = if ver_conexion { (false, None) } else { (activa, ajustes) };
        let Some(antes) = ajustes else {
            ui.add_space(ui.available_height() * 0.08);
            ui.vertical_centered(|ui| {
                ui.set_max_width(500.0);
                self.arte.conexion(ui);
                ui.label(RichText::new("ASTRO A50").size(24.0).strong());
                ui.add_space(6.0);
                match &error {
                    Some(e) => drop(ui.colored_label(tema().mal, e.to_string())),
                    None if activa => suave(ui, "Leyendo los ajustes de la base…"),
                    None => suave(ui, "Al conectar, la app lee los ajustes de la base. Cierra antes ASTRO Command Center: no pueden usarla a la vez."),
                }
                ui.add_space(12.0);
                if !activa {
                    if ui.add(principal("Conectar con la base")).clicked() {
                        self.a50.conectar();
                    }
                    ui.add_space(6.0);
                    if ui.checkbox(&mut self.cfg.conectar_a50, "Conectar siempre al abrir la app").changed() {
                        self.guardar_cfg();
                    }
                }
            });
            return;
        };
        let mut nuevo = antes.clone();
        let mut activo = estado.preset_activo.clamp(1, 3);
        let mut extra = Vec::new();

        Panel::top("estado").show_separator_line(false).frame(Frame::new().inner_margin(Margin { bottom: 12, ..Default::default() })).show(ui, |ui| {
            ui.horizontal(|ui| {
                let (t, c) = match (estado.en_base, estado.encendido) {
                    (true, _) if estado.cargando => ("Cargando en la base", tema().bien),
                    (true, _) => ("En la base", tema().bien),
                    (_, true) => ("En uso", tema().bien),
                    _ => ("Apagados", tema().suave),
                };
                ui.label(RichText::new("ASTRO A50").size(20.0).strong());
                ui.colored_label(c, t);
                if self.simulado {
                    ui.colored_label(tema().pluma, "Modo simulado");
                }
            });
            if let Some(e) = &error {
                ui.colored_label(tema().mal, e.to_string());
            }
        });

        Panel::bottom("guardar").show_separator_line(false).frame(Frame::new().inner_margin(Margin { top: 10, ..Default::default() })).show(ui, |ui| {
            ui.horizontal(|ui| {
                let cambios = guardados.as_ref().is_some_and(|g| *g != antes);
                suave(ui, if guardando { "Guardando…" } else if cambios { "Hay cambios activos sin guardar: se pierden al apagar los auriculares." } else { "Todo está guardado en los auriculares." });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_enabled_ui(cambios && !guardando, |ui| {
                        if ui.add(principal("Guardar en los A50")).clicked() {
                            extra.push(OA::Guardar);
                        }
                        if ui.button("Descartar cambios").clicked()
                            && let Some(g) = &guardados
                        {
                            nuevo = g.clone();
                            self.nombre_eq = None;
                        }
                    });
                });
            });
        });

        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.pagina {
                Pagina::Ecualizador => self.ecualizador(ui, &mut nuevo, &mut activo),
                Pagina::Microfono => microfono(ui, &mut nuevo),
                Pagina::Mezcla => mezcla(ui, &mut nuevo, estado.balance_actual),
                _ => base(ui, &mut nuevo, &fw, conectada),
            });
        });

        let mut ordenes = a50::diferencias(&antes, &nuevo);
        if activo != estado.preset_activo {
            ordenes.push(OA::Activar(activo));
        }
        ordenes.extend(extra);
        if !ordenes.is_empty() {
            let mut v = self.a50.vista.lock().unwrap();
            v.ajustes = Some(nuevo);
            v.estado.preset_activo = activo;
            for o in ordenes {
                self.a50.enviar(&mut v, o);
            }
        }
    }

    // ---------- Baterías ----------

    /// Auriculares arriba y mouse abajo, a la derecha de todas las páginas.
    fn baterias(&self, ui: &mut Ui, franja: Rect) {
        let a50 = {
            let v = self.a50.vista.lock().unwrap();
            let e = &v.estado;
            match (v.ajustes.is_some(), e.encendido || e.en_base) {
                (false, _) if v.error.is_some() => Carga::Nada("Sin conexión", "Mira «Base y energía»".into()),
                (false, _) if v.activa => Carga::Nada("Leyendo…", String::new()),
                (false, _) => Carga::Nada("Sin conectar", "Conecta con la base en «Base y energía»".into()),
                (_, false) => Carga::Nada("Apagados", "Los auriculares están apagados".into()),
                _ => Carga::Hay(e.bateria, e.cargando, "ASTRO A50".into()),
            }
        };
        // Sin los A50 conectados se muestran otros auriculares que informen su batería.
        let otros = self.auriculares.vista.lock().unwrap().lista.iter().find_map(|a| a.bateria.map(|(p, c)| Carga::Hay(p, c, a.nombre.clone())));
        let a50 = match (a50, otros) {
            (Carga::Nada(..), Some(o)) => o,
            (a, _) => a,
        };
        let razer = self.razer.vista.lock().unwrap().raton.as_ref().and_then(|r| r.bateria.map(|(p, c)| Carga::Hay(p, c, r.nombre.clone())));
        let raton = match &self.raton.vista.lock().unwrap().estado {
            Err(_) if razer.is_some() => razer.unwrap(),
            Err(f) => Carga::Nada(if *f == raton::Falla::Apagado { "Apagado" } else { "Sin datos" }, texto_falla(f)),
            Ok(r) => match r.porcentaje {
                Some(p) => Carga::Hay(p, r.cargando, r.nombre.clone()),
                None => Carga::Nada("Cargando", format!("{}: todavía sin medir", r.nombre)),
            },
        };
        for (i, (nombre, c)) in [("Auriculares", a50), ("Mouse", raton)].into_iter().enumerate() {
            let fila = Rect::from_min_size(pos2(franja.right() - 230.0, franja.top() + i as f32 * 25.0), vec2(230.0, 22.0));
            ui.scope_builder(UiBuilder::new().max_rect(fila).layout(Layout::right_to_left(Align::Center)), |ui| {
                let (valor, color, texto, ayuda) = match c {
                    Carga::Hay(p, carga, ayuda) => {
                        let color = if p <= 20 && !carga { tema().mal } else { tema().bien.gamma_multiply(0.75) };
                        (p, color, format!("{p} %{}", if carga { ", cargando" } else { "" }), ayuda)
                    }
                    Carga::Nada(t, ayuda) => (0, Color32::TRANSPARENT, t.into(), ayuda),
                };
                let b = ui.add(ProgressBar::new(valor as f32 / 100.0).desired_width(130.0).fill(color).text(texto));
                if !ayuda.is_empty() {
                    b.on_hover_text(ayuda);
                }
                suave(ui, nombre);
            });
        }
    }

    // ---------- Mouse ----------

    fn mouse(&mut self, ui: &mut Ui) {
        let (estado, error, apretados) = {
            let v = self.raton.vista.lock().unwrap();
            (v.estado.clone(), v.error.clone(), v.apretados)
        };
        Panel::bottom("creditos").show_separator_line(false).frame(Frame::new()).show(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
                let t = RichText::new("Razer: datos de OpenRazer").size(9.0).color(tema().suave.gamma_multiply(0.7));
                ui.add(Hyperlink::from_label_and_url(t, "https://openrazer.github.io"));
                let t = RichText::new("Protocolo tomado de OpenLogi (Apache-2.0)").size(9.0).color(tema().suave.gamma_multiply(0.7));
                ui.add(Hyperlink::from_label_and_url(t, "https://github.com/AprilNEA/OpenLogi"));
            });
        });
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let razer = self.mouse_razer(ui);
            let hay = estado.is_ok();
            // Un Logitech que no contesta aparece en la lista general.
            let otros: Vec<String> = self.auriculares.vista.lock().unwrap().ratones.iter().filter(|(_, l)| !(hay && *l)).map(|(n, _)| n.clone()).collect();
            let e = match &estado {
                Ok(e) => e,
                Err(f) => {
                    if !razer {
                        ui.label(RichText::new("Mouse").size(20.0).strong());
                        ui.add_space(8.0);
                    }
                    if *f == raton::Falla::Apagado || matches!(f, raton::Falla::Otra(_)) {
                        suave(ui, &texto_falla(f));
                        ui.add_space(8.0);
                    }
                    self.otros_mouses(ui, &otros);
                    self.botones_generales(ui, "Botones");
                    self.puntero(ui);
                    return;
                }
            };
            ui.label(RichText::new(&e.nombre).size(20.0).strong());
            ui.add_space(8.0);
            if let Some(t) = &error {
                ui.colored_label(tema().mal, t);
                ui.add_space(6.0);
            }
            let mut nuevo = self.cfg.raton.clone();
            let mut volver = false;
            tarjeta(ui, "Sensibilidad", |ui| {
                // Lo que se arrastra vive aparte hasta soltar: recién ahí se le habla al mouse.
                let clave = Id::unique("dpi_arrastrado");
                let mut v = ui.data(|m| m.get_temp::<u16>(clave)).unwrap_or(e.dpi);
                let (min, max) = (e.dpis[0], *e.dpis.last().unwrap());
                fila(ui, "DPI", |ui| {
                    let r = ui.add(Slider::new(&mut v, min..=max).logarithmic(true));
                    v = cercano(&e.dpis, v);
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        nuevo.dpi = Some(v).filter(|v| *v != e.dpi).or(nuevo.dpi);
                        ui.data_mut(|m| m.remove::<u16>(clave));
                    } else if r.dragged() {
                        ui.data_mut(|m| m.insert_temp(clave, v));
                    }
                    false
                });
                fila(ui, "Valores rápidos", |ui| {
                    for d in raton::DPI_RAPIDOS {
                        if ui.selectable_label(e.dpi == d, d.to_string()).clicked() {
                            nuevo.dpi = Some(d);
                        }
                    }
                    false
                });
            });
            tarjeta(ui, "Frecuencia de respuesta", |ui| {
                fila(ui, "Envíos por segundo", |ui| {
                    for h in &e.hzs {
                        if ui.selectable_label(e.hz == *h, format!("{h} Hz")).clicked() && e.hz != *h {
                            nuevo.hz = Some(*h);
                        }
                    }
                    false
                });
                suave(ui, "Más frecuencia es más fluido; menos, gasta menos batería.");
            });
            tarjeta(ui, "Botones", |ui| {
                self.botones(ui, &mut nuevo.botones, apretados);
            });
            tarjeta(ui, "Quién manda", |ui| {
                ui.label(if e.de_la_app { "Ahora manda esta app." } else { "Ahora manda el perfil guardado en el mouse." });
                suave(ui, "Al cambiar algo aquí pasa a mandar la app. El botón de DPI recorre entonces los valores rápidos.");
                ui.add_space(6.0);
                let hay = nuevo != raton::Elegido::default();
                ui.horizontal(|ui| {
                    if ui.add_enabled(hay || e.de_la_app, Button::new("Volver al perfil del mouse")).on_hover_text("Descarta lo elegido aquí").clicked() {
                        nuevo = Default::default();
                        volver = true;
                    }
                    let r = ui.add_enabled(hay || self.inicio, Checkbox::new(&mut self.inicio, "Aplicar al iniciar Windows"));
                    if r.on_hover_text("Es el mismo inicio que usa la cámara").changed()
                        && let Err(x) = config::iniciar_con_windows(self.inicio)
                    {
                        self.inicio = !self.inicio;
                        self.aviso = Some(format!("No se pudo cambiar el inicio con Windows: {x}"));
                    }
                });
            });
            suave(ui, "El mouse olvida estos cambios al apagarse. La app los repone mientras está abierta.");
            if nuevo != self.cfg.raton {
                self.cfg.raton = nuevo.clone();
                self.guardar_cfg();
                // Sin nada elegido, el mando vuelve al mouse.
                volver = nuevo == raton::Elegido::default();
                if !volver {
                    self.raton.enviar(raton::Orden::Aplicar(nuevo));
                }
            }
            if volver {
                self.raton.enviar(raton::Orden::PerfilDelMouse);
            }
            ui.add_space(10.0);
            self.otros_mouses(ui, &otros);
            if razer || !otros.is_empty() {
                self.botones_generales(ui, "Botones de los demás mouses");
            }
            self.puntero(ui);
        }));
    }

    /// Mouses sin opciones propias en la app.
    fn otros_mouses(&mut self, ui: &mut Ui, l: &[String]) {
        for n in l {
            tarjeta(ui, n, |ui| suave(ui, "Conectado. Sus botones y el puntero se cambian aquí abajo; el DPI, con el botón del mouse o el programa de su marca."));
        }
    }

    /// Velocidad del puntero de Windows, para cualquier mouse.
    fn puntero(&mut self, ui: &mut Ui) {
        let Some((actual, precision)) = crate::acciones::puntero() else { return };
        tarjeta(ui, "Puntero de Windows", |ui| {
            fila(ui, "Velocidad", |ui| {
                let clave = Id::unique("puntero");
                let mut v = ui.data(|m| m.get_temp::<u32>(clave)).unwrap_or(actual);
                let r = ui.add(Slider::new(&mut v, 1..=20));
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    ui.data_mut(|m| m.remove::<u32>(clave));
                    if !self.simulado && !crate::acciones::poner_puntero(v, precision) {
                        self.aviso = Some("Windows no aceptó el cambio del puntero".into());
                    }
                } else if r.dragged() {
                    ui.data_mut(|m| m.insert_temp(clave, v));
                }
                if actual != 10 && ui.small_button("Normal").clicked() && !self.simulado {
                    crate::acciones::poner_puntero(10, precision);
                }
                false
            });
            let mut p = precision;
            if ui.checkbox(&mut p, "Mejorar la precisión del puntero").on_hover_text("Es la aceleración de Windows. Para juegos suele convenir sin marcar").changed() && !self.simulado {
                crate::acciones::poner_puntero(actual, p);
            }
        });
    }

    fn botones(&mut self, ui: &mut Ui, mapa: &mut std::collections::BTreeMap<u8, Accion>, apretados: u16) {
        if let Some(b) = self.grabando {
            match ui.input(combinacion) {
                Some(Some(t)) => {
                    mapa.insert(b, Accion::Teclas(t));
                    self.grabando = None;
                }
                Some(None) => self.grabando = None,
                None => {}
            }
        }
        let macros: Vec<String> = self.cfg.teclado.macros.iter().map(|m| m.nombre.clone()).collect();
        for (boton, nombre) in raton::REASIGNABLES {
            let normal = if boton == raton::BOTON_DPI { Accion::CicloDpi } else { Accion::Clic(boton + 1) };
            let actual = mapa.get(&boton).unwrap_or(&normal).clone();
            let mut nueva = actual.clone();
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(vec2(210.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
                    ui.set_min_width(210.0);
                    let c = if apretados & 1 << boton != 0 { tema().pluma } else { tema().texto };
                    ui.colored_label(c, nombre);
                });
                if self.grabando == Some(boton) {
                    ui.colored_label(tema().pluma, "Aprieta la combinación (Esc cancela)");
                    if ui.button("Cancelar").clicked() {
                        self.grabando = None;
                    }
                    return;
                }
                ComboBox::from_id_salt(("boton", boton)).width(230.0).height(420.0).truncate().selected_text(actual.nombre()).show_ui(ui, |ui| {
                    let mut op = |ui: &mut Ui, a: Accion| {
                        let t = a.nombre();
                        ui.selectable_value(&mut nueva, a, t);
                    };
                    if !macros.is_empty() {
                        suave(ui, "Macros");
                        for m in &macros {
                            op(ui, Accion::Macro(m.clone()));
                        }
                    }
                    suave(ui, "Mouse");
                    for a in [Accion::Clic(3), Accion::Clic(4), Accion::Clic(5), Accion::CicloDpi, Accion::Nada] {
                        op(ui, a);
                    }
                    let mut grupo = "";
                    for (g, _, t) in ATAJOS {
                        if g != grupo {
                            grupo = g;
                            suave(ui, g);
                        }
                        op(ui, Accion::Teclas(t.to_vec()));
                    }
                });
                if ui.button("Grabar teclas").on_hover_text("Usa cualquier combinación de teclas").clicked() {
                    self.grabando = Some(boton);
                }
                if ui.button("Abrir programa").clicked()
                    && let Some(p) = rfd::FileDialog::new().set_title("Programa o archivo para este botón").pick_file()
                {
                    nueva = Accion::Abrir(p);
                }
                if actual != normal && ui.button("Restablecer").clicked() {
                    nueva = normal.clone();
                }
            });
            if nueva != actual {
                if nueva == normal {
                    mapa.remove(&boton);
                } else {
                    mapa.insert(boton, nueva);
                }
            }
        }
        if !mapa.is_empty() {
            let mut fondo = !self.cfg.raton_solo_ventana;
            if ui.checkbox(&mut fondo, "Que funcionen también con la ventana cerrada").on_hover_text("Deja un proceso liviano sin ventana. Termina al desmarcar esto y cerrar la app").changed() {
                self.cfg.raton_solo_ventana = !fondo;
                self.guardar_cfg();
            }
        }
    }

    // ---------- Energía ----------

    fn releer_energia(&mut self) {
        self.energia = Energia::leer();
        self.energia_leida = std::time::Instant::now();
    }

    fn ventana_energia(&mut self, ctx: Context) {
        let mut hecho: Option<Result<(), String>> = None;
        let mut cerrar = false;
        let marco = Frame::new().fill(tema().panel).stroke(Stroke::new(1.0, tema().borde)).corner_radius(10).inner_margin(20);
        let e = &mut self.energia;
        let m = Modal::new(Id::unique("energia")).frame(marco).show(&ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new("Opciones de energía").size(20.0).strong());
            ui.add_space(8.0);
            ui.label(RichText::new("Plan").color(tema().pluma));
            for p in &e.planes {
                if ui.radio(e.activo == Some(p.id), &p.nombre).clicked() && e.activo != Some(p.id) {
                    hecho = Some(Energia::activar(&p.id));
                }
            }
            ui.add_space(12.0);
            ui.label(RichText::new(format!("Configuración de «{}»", e.nombre_activo())).color(tema().pluma));
            if e.con_bateria {
                suave(ui, "Valores para cuando el equipo usa la batería.");
            }
            let (minimo, maximo) = (e.valores[CPU_MIN], e.valores[CPU_MAX]);
            for (i, k) in AJUSTES.iter().enumerate() {
                let Some(v) = &mut e.valores[i] else { continue };
                let mut nuevo = None;
                fila(ui, k.nombre, |ui| {
                    if k.es_tiempo {
                        ComboBox::from_id_salt(k.nombre).width(150.0).selected_text(energia::tiempo(*v)).show_ui(ui, |ui| {
                            for t in [60, 120, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10_800, 18_000, 0] {
                                if ui.selectable_label(*v == t, energia::tiempo(t)).clicked() {
                                    nuevo = Some(t);
                                }
                            }
                        });
                    } else {
                        // El mínimo nunca puede superar al máximo.
                        let rango = if i == CPU_MIN { 0..=maximo.unwrap_or(100) } else { minimo.unwrap_or(0).max(5)..=100 };
                        ui.spacing_mut().slider_width = 130.0;
                        let r = ui.add(Slider::new(v, rango).suffix(" %"));
                        // Se escribe al soltar, no en cada paso del arrastre.
                        if r.drag_stopped() || (r.changed() && !r.dragged()) {
                            nuevo = Some(*v);
                        }
                    }
                    false
                });
                if let Some(n) = nuevo {
                    *v = n;
                    hecho = Some(e.poner(i, n));
                }
            }
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                for (t, args) in [("Configuración avanzada", ["powercfg.cpl,,3"]), ("Abrir en Windows", ["powercfg.cpl"])] {
                    if ui.button(t).clicked()
                        && let Err(e) = std::process::Command::new("control.exe").args(args).spawn()
                    {
                        hecho = Some(Err(e.to_string()));
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| cerrar = ui.add(principal("Listo")).clicked());
            });
        });
        if let Some(r) = hecho {
            if let Err(e) = r {
                self.aviso = Some(format!("Windows no aceptó el cambio de energía: {e}"));
            }
            self.releer_energia();
        }
        if cerrar || m.should_close() {
            self.menu_energia = false;
        }
    }

    // ---------- Audio de Windows ----------

    /// Todos los dispositivos de Windows, o solo los de un auricular.
    fn sonido(&mut self, ui: &mut Ui, solo: Option<String>) {
        let (mut lista, niveles, probando, error) = {
            let v = self.audio.vista.lock().unwrap();
            let suyos = |d: &audio::Dispositivo| solo.as_ref().is_none_or(|n| auriculares::es_de(n, &d.nombre));
            let (lista, niveles): (Vec<_>, Vec<_>) = v.lista.iter().enumerate().filter(|(_, d)| suyos(d)).map(|(i, d)| (d.clone(), v.niveles.get(i).copied().unwrap_or(0.0))).unzip();
            (lista, niveles, v.probando.clone(), v.error.clone())
        };
        // Desarrollo: `LUCKY_RETORNO` muestra el control aunque ningún aparato lo tenga.
        if cfg!(debug_assertions) && self.simulado && std::env::var("LUCKY_RETORNO").is_ok() {
            lista.iter_mut().filter(|d| d.salida).for_each(|d| d.retorno = Some(crate::retorno::Retorno { silencio: Some(false), volumen: Some(0.7) }));
        }
        let mut ordenes = Vec::new();
        ui.horizontal(|ui| {
            ui.label(RichText::new(solo.as_deref().unwrap_or("Sonido de Windows")).size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Panel de sonido de Windows").on_hover_text("Mejoras, formato y opciones avanzadas").clicked()
                    && let Err(e) = std::process::Command::new("control.exe").arg("mmsys.cpl").spawn()
                {
                    self.aviso = Some(format!("No se pudo abrir el panel: {e}"));
                }
            });
        });
        if let Some(e) = &error {
            ui.colored_label(tema().mal, format!("Windows rechazó el cambio: {e}"));
        }
        ui.add_space(8.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            // El orden de la página general no cambia desde la de un auricular.
            let mut aparte = self.cfg.orden_audio.clone();
            let orden = if solo.is_some() { &mut aparte } else { &mut self.cfg.orden_audio };
            if lista_audio(ui, &mut lista, &niveles, probando.as_deref(), orden, &mut ordenes) && solo.is_none() {
                self.guardar_cfg();
            }
            if solo.is_some() && !lista.is_empty() && lista.iter().all(|d| d.retorno.is_none()) {
                suave(ui, "Estos auriculares no le ofrecen a Windows un control para tu propia voz. Si te escuchas, revisa que «Escuchar» esté desmarcado en el micrófono.");
            }
        });
        // El modo simulado es para mirar la interfaz: no cambia nada de Windows.
        if self.simulado {
            ordenes.clear();
        }
        if !ordenes.is_empty() {
            let mut todos = self.audio.vista.lock().unwrap().lista.clone();
            // Solo puede haber un predeterminado por tipo: se refleja al momento.
            for o in &ordenes {
                let (OS::Predeterminado(id) | OS::Llamadas(id)) = o else { continue };
                let Some(tipo) = lista.iter().find(|d| d.id == *id).map(|d| d.salida) else { continue };
                for d in lista.iter_mut().chain(&mut todos).filter(|d| d.salida == tipo) {
                    match o {
                        OS::Predeterminado(_) => d.predeterminado = d.id == *id,
                        _ => d.llamadas = d.id == *id,
                    }
                }
            }
            let mut v = self.audio.vista.lock().unwrap();
            for d in lista {
                if let Some(x) = todos.iter_mut().find(|x| x.id == d.id) {
                    *x = d;
                }
            }
            v.lista = todos;
            for o in ordenes {
                self.audio.enviar(&mut v, o);
            }
        }
    }

    fn ecualizador(&mut self, ui: &mut Ui, a: &mut Ajustes, activo: &mut u8) {
        ui.horizontal(|ui| {
            for i in 1..=3u8 {
                let p = &a.presets[i as usize - 1];
                let t = if p.nombre.is_empty() { format!("Ranura {i}") } else { format!("{i} · {}", p.nombre) };
                if ui.add(Button::selectable(*activo == i, t).min_size(vec2(130.0, 32.0))).clicked() {
                    *activo = i;
                    self.nombre_eq = None;
                }
            }
        });
        ui.add_space(8.0);
        let p: &mut Preset = &mut a.presets[*activo as usize - 1];
        curva(ui, p);
        ui.add_space(8.0);
        ui.columns(5, |cols| {
            for (i, (ui, b)) in cols.iter_mut().zip(&mut p.bandas).enumerate() {
                Frame::new().fill(tema().panel).stroke(Stroke::new(1.0, tema().borde)).corner_radius(8).inner_margin(10).show(ui, |ui| {
                    ui.label(RichText::new(["Graves", "Medios graves", "Medios", "Medios agudos", "Agudos"][i]).strong());
                    let mut campo = |t: &str, w: DragValue<'_>| {
                        ui.horizontal(|ui| {
                            suave(ui, t);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.add(w));
                        });
                    };
                    campo("Ganancia", DragValue::new(&mut b.ganancia).range(-a50::GANANCIA_MAX..=a50::GANANCIA_MAX).speed(0.05).suffix(" dB"));
                    campo("Frec.", DragValue::new(&mut b.frecuencia).range(a50::FREC_MIN..=a50::FREC_MAX).speed(b_vel(i)).suffix(" Hz"));
                    if (1..4).contains(&i) {
                        campo("Ancho", DragValue::new(&mut b.ancho).range(a50::ANCHO_MIN..=a50::ANCHO_MAX).speed(0.01).fixed_decimals(1));
                    } else {
                        suave(ui, "Repisa");
                    }
                });
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            suave(ui, "Nombre");
            let mut t = match &self.nombre_eq {
                Some((n, t)) if n == activo => t.clone(),
                _ => p.nombre.clone(),
            };
            let r = ui.add(TextEdit::singleline(&mut t).desired_width(170.0));
            if r.changed() {
                self.nombre_eq = Some((*activo, a50::recortar(&t).to_string()));
            }
            if r.lost_focus()
                && let Some((_, t)) = self.nombre_eq.take()
                && !t.trim().is_empty()
            {
                p.nombre = t.trim().to_string();
            }
            ComboBox::from_id_salt("fabrica").selected_text("Cargar uno de fábrica").width(170.0).show_ui(ui, |ui| {
                for f in eq::fabrica() {
                    if ui.selectable_label(false, &f.nombre).clicked() {
                        *p = f;
                    }
                }
            });
            if ui.button("Importar…").clicked()
                && let Some(r) = rfd::FileDialog::new().add_filter("Ecualizador ASTRO", &["astroeq", "ini"]).pick_file()
            {
                match std::fs::read_to_string(&r).map_err(|e| e.to_string()).and_then(|t| eq::de_texto(&t)) {
                    Ok(x) => *p = x,
                    Err(e) => self.aviso = Some(format!("No se pudo importar: {e}")),
                }
            }
            if ui.button("Exportar…").clicked()
                && let Some(r) = rfd::FileDialog::new().add_filter("Ecualizador ASTRO", &["astroeq"]).set_file_name(format!("{}.astroeq", p.nombre)).save_file()
                && let Err(e) = std::fs::write(r, eq::a_texto(p))
            {
                self.aviso = Some(format!("No se pudo exportar: {e}"));
            }
        });
    }
}

/// Desarrollo: con `LUCKY_FOTO=ruta` guarda la ventana ya asentada (RGBA sin comprimir, con ancho y alto en el nombre) y sale.
#[cfg(debug_assertions)]
fn foto(ctx: &Context) {
    let Ok(ruta) = std::env::var("LUCKY_FOTO") else { return };
    // `LUCKY_ESPERA=segundos` da tiempo a tocar algo antes.
    static LISTA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let espera = std::env::var("LUCKY_ESPERA").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if ctx.cumulative_frame_nr() >= 12 && ctx.input(|i| i.time) >= espera && !LISTA.swap(true, std::sync::atomic::Ordering::Relaxed) {
        ctx.request_screenshot(move |i| {
            let [w, h] = i.resolution();
            let _ = std::fs::write(format!("{ruta}.{w}x{h}"), i.as_raw());
            std::process::exit(0);
        });
    }
    ctx.request_repaint();
}

impl eframe::App for App {
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.simulado {
            return;
        }
        if self.pendiente {
            self.guardar_cfg();
        }
        let fondo = self.cfg.en_fondo();
        self.raton.cerrar(!self.cfg.raton_en_fondo());
        // Antes que las teclas: al soltar la tableta se sueltan también sus botones.
        self.tabletas.cerrar();
        self.motor.cerrar();
        // Si se reinicia, el programa nuevo toma el mando enseguida.
        if fondo && !REINICIAR.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = crate::fondo::lanzar();
        }
    }

    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let ver = self.pagina == Pagina::Volantes && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if ver != self.volantes_activos {
            self.volantes_activos = ver;
            self.volantes.enviar(volantes::Orden::Activa(ver));
        }
        let ver = self.pagina == Pagina::Tabletas && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if ver != self.tabletas_activas {
            self.tabletas_activas = ver;
            self.tabletas.activa(ver);
        }
        if self.pendiente && !ctx.input(|i| i.pointer.any_down()) {
            self.pendiente = false;
            self.guardar_cfg();
        }
        // Minimizada o en otra página, no se consulta ni se mide el audio.
        let visible = matches!(self.pagina, Pagina::Audio | Pagina::Auriculares | Pagina::Sonido) && !ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        if visible != self.audio_visible {
            self.audio_visible = visible;
            let mut v = self.audio.vista.lock().unwrap();
            self.audio.enviar(&mut v, OS::Activa(visible));
        }
        let cuadro = self.cam.vista.lock().unwrap().cuadro.take();
        if let Some(c) = cuadro {
            let img = ColorImage::new([c.ancho, c.alto], c.px);
            match &mut self.textura {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.textura = Some(ctx.load_texture("camara", img, TextureOptions::LINEAR)),
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        foto(ui.ctx());
        if self.entrada.as_mut().is_some_and(|e| !e.mostrar(ui.ctx())) {
            self.entrada = None;
        }
        let antes = self.pagina;
        let conectados = self.lista_auriculares();
        let mut plegar: Option<String> = None;
        self.arte.paisaje(ui, ui.max_rect());
        Panel::left("menu").exact_size(200.0).resizable(false).show_separator_line(false).frame(Frame::new().fill(tema().panel.gamma_multiply(0.82)).inner_margin(14)).show(ui, |ui| {
            let ancho = ui.available_width();
            self.arte.cabecera(ui, ancho);
            ui.add_space(10.0);
            // Renglones juntos: así queda lugar para el dibujo del pie.
            ui.spacing_mut().item_spacing.y = 2.0;
            if renglon(ui, self.pagina == Pagina::Camara, "Cámara").clicked() {
                self.pagina = Pagina::Camara;
            }
            ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                // Los conectados se despliegan acá, cada uno con sus propias opciones.
                let abierto = !self.cfg.plegados.contains("Auriculares");
                let r = renglon(ui, self.pagina == Pagina::Auriculares, if conectados.is_empty() { "Auriculares" } else { "     Auriculares" });
                if !conectados.is_empty() {
                    flecha(ui, r.rect, 0.0, abierto);
                }
                if r.clicked() {
                    // La primera vez abre la página; después, o en la flecha, pliega y despliega.
                    let en_flecha = r.interact_pointer_pos().is_some_and(|p| p.x < r.rect.left() + 26.0);
                    if !conectados.is_empty() && (self.pagina == Pagina::Auriculares || en_flecha || !abierto) {
                        plegar = Some("Auriculares".into());
                    }
                    if !en_flecha || conectados.is_empty() {
                        self.pagina = Pagina::Auriculares;
                    }
                }
                for a in conectados.iter().filter(|_| abierto) {
                    let desplegado = !self.cfg.plegados.contains(&a.nombre);
                    let r = renglon(ui, false, &format!("          {}", a.nombre));
                    flecha(ui, r.rect, 14.0, desplegado);
                    if r.clicked() {
                        plegar = Some(a.nombre.clone());
                    }
                    let opciones: &[(Pagina, &str)] = match a {
                        a if a.a50 => &[(Pagina::Ecualizador, "Ecualizador"), (Pagina::Microfono, "Micrófono"), (Pagina::Mezcla, "Mezcla"), (Pagina::Base, "Base y energía")],
                        a if a.bateria.is_some() || a.voz => &[(Pagina::Sonido, "Volumen"), (Pagina::Estado, "Batería y voz")],
                        _ => &[(Pagina::Sonido, "Volumen")],
                    };
                    for (p, t) in opciones.iter().filter(|_| desplegado) {
                        if renglon(ui, self.pagina == *p && (a.a50 || a.nombre == self.auricular), &format!("           {t}")).clicked() {
                            self.pagina = *p;
                            self.auricular = a.nombre.clone();
                        }
                    }
                }
                let mut ir = |ui: &mut Ui, p: Pagina, t: &str| {
                    if renglon(ui, self.pagina == p, t).clicked() {
                        self.pagina = p;
                    }
                };
                ir(ui, Pagina::Raton, "Mouse");
                ir(ui, Pagina::Teclado, "Teclado");
                ir(ui, Pagina::Volantes, "Volantes");
                ir(ui, Pagina::Tabletas, "Tabletas gráficas");
                ir(ui, Pagina::Audio, "Sonido de Windows");
                ir(ui, Pagina::Configuracion, "Configuración");
            });
            self.arte.pie(ui, ancho, self.pagina);
        });
        if let Some(n) = plegar {
            if !self.cfg.plegados.remove(&n) {
                self.cfg.plegados.insert(n);
            }
            self.guardar_cfg();
        }
        // Si se desconecta el que se estaba viendo, se vuelve a la lista.
        let sigue = match self.pagina {
            Pagina::Ecualizador | Pagina::Microfono | Pagina::Mezcla | Pagina::Base => conectados.iter().any(|a| a.a50),
            Pagina::Sonido | Pagina::Estado => conectados.iter().any(|a| a.nombre == self.auricular),
            _ => true,
        };
        if !sigue {
            self.pagina = Pagina::Auriculares;
        }
        // Se vuelve a buscar al cambiar de página o al volver a la ventana, no todo el tiempo.
        let foco = ui.input(|i| i.focused);
        if antes != self.pagina || (foco && !self.con_foco) {
            self.auriculares.buscar();
        }
        self.con_foco = foco;
        if antes != self.pagina {
            self.dejar_volantes();
            self.dejar_tabletas();
        }
        CentralPanel::default().frame(Frame::new().inner_margin(18)).show(ui, |ui| {
            if let Some(t) = self.aviso.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(tema().mal, t);
                    if ui.small_button("Cerrar").clicked() {
                        self.aviso = None;
                    }
                });
                ui.add_space(8.0);
            }
            let version = self.actualizar.estado.lock().unwrap().clone();
            if self.pagina != Pagina::Configuracion && matches!(version, EstadoVersion::Hay(_) | EstadoVersion::Bajando(_) | EstadoVersion::Lista) {
                self.oferta(ui, &version);
                ui.add_space(8.0);
            }
            // El plan también puede cambiarse desde Windows.
            if self.energia_leida.elapsed().as_secs() >= 5 && !self.menu_energia {
                self.releer_energia();
            }
            let (franja, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            ui.scope_builder(UiBuilder::new().max_rect(franja), |ui| {
                ui.vertical_centered(|ui| {
                    let t = format!("Energía: {}", self.energia.nombre_activo());
                    if ui.button(t).on_hover_text("Cambiar el plan de energía de Windows y su configuración").clicked() {
                        self.releer_energia();
                        self.menu_energia = true;
                    }
                });
            });
            self.baterias(ui, franja);
            ui.add_space(8.0);
            if antes != self.pagina {
                self.salir_de_teclado();
            } else {
                self.motor.reposar();
            }
            if self.menu_energia {
                self.ventana_energia(ui.ctx().clone());
            }
            if self.pagina == Pagina::Camara {
                self.pagina_camara(ui);
            } else {
                if self.quiere_ver {
                    // Fuera de la página de la cámara no tiene sentido gastar CPU en video.
                    self.quiere_ver = false;
                    let mut v = self.cam.vista.lock().unwrap();
                    self.cam.enviar(&mut v, OC::Parar);
                }
                match self.pagina {
                    Pagina::Audio => self.sonido(ui, None),
                    Pagina::Sonido => self.sonido(ui, Some(self.auricular.clone())),
                    Pagina::Estado => self.estado_auricular(ui),
                    Pagina::Raton => self.mouse(ui),
                    Pagina::Teclado => self.teclado(ui),
                    Pagina::Auriculares => self.conectados(ui),
                    Pagina::Volantes => self.volantes(ui),
                    Pagina::Tabletas => self.tabletas(ui),
                    Pagina::Configuracion => self.configuracion(ui),
                    _ => self.auriculares(ui),
                }
            }
        });
    }
}

fn renglon(ui: &mut Ui, elegido: bool, t: &str) -> Response {
    ui.add_sized([ui.available_width(), 26.0], Button::selectable(elegido, t).truncate().right_text(""))
}

/// Flecha de lo que se despliega en el menú.
fn flecha(ui: &Ui, r: Rect, sangria: f32, abierto: bool) {
    let c = pos2(r.left() + 13.0 + sangria, r.center().y);
    let p = if abierto { [vec2(-4.5, -2.5), vec2(4.5, -2.5), vec2(0.0, 3.5)] } else { [vec2(-2.5, -4.5), vec2(3.5, 0.0), vec2(-2.5, 4.5)] };
    ui.painter().add(Shape::convex_polygon(p.map(|v| c + v).to_vec(), tema().suave, Stroke::NONE));
}

fn dispositivo(ui: &mut Ui, d: &mut audio::Dispositivo, nivel: f32, probando: bool, salidas: &[(String, String)], ordenes: &mut Vec<OS>) -> (Rect, Response) {
    let clave = Id::unique(("opciones", &d.id));
    let mut abierto = ui.data(|m| m.get_temp::<bool>(clave).or_else(|| m.get_temp(Id::unique("todas_abiertas")))).unwrap_or(false);
    let antes = d.avanzado.clone();
    let marco = Frame::new().fill(tema().panel).stroke(Stroke::new(1.0, tema().borde)).corner_radius(8).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let asa = ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(16.0, 24.0), Sense::hover());
            // Identidad propia: la automática cambia con el puesto y cortaría el arrastre.
            let asa = ui.interact(r, Id::unique(("asa", &d.id)), Sense::drag());
            let c = if asa.hovered() || asa.dragged() { tema().pluma } else { tema().suave };
            for (x, y) in [(-3.0, -6.0), (3.0, -6.0), (-3.0, 0.0), (3.0, 0.0), (-3.0, 6.0), (3.0, 6.0)] {
                ui.painter().circle_filled(r.center() + vec2(x, y), 1.6, c);
            }
            let asa = asa.on_hover_cursor(CursorIcon::Grab).on_hover_text("Arrastra para cambiar el orden");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::selectable(d.llamadas, "Para llamadas")).on_hover_text("Lo usan Discord, Teams y otros programas de voz").clicked() && !d.llamadas {
                    ordenes.push(OS::Llamadas(d.id.clone()));
                }
                if ui.add(Button::selectable(d.predeterminado, "Predeterminado")).clicked() && !d.predeterminado {
                    ordenes.push(OS::Predeterminado(d.id.clone()));
                }
                let t = match (probando, d.salida) {
                    (true, false) => "Detener",
                    _ => "Probar",
                };
                let ayuda = if d.salida { "Suena un tono suave" } else { "Abre el micrófono hasta un minuto para ver su nivel. No se graba nada" };
                if ui.button(t).on_hover_text(ayuda).clicked() {
                    ordenes.push(if probando { OS::DejarDeProbar } else { OS::Probar(d.id.clone()) });
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(Label::new(RichText::new(&d.nombre).strong()).truncate()).on_hover_text(format!("{}\n{}, {}", d.nombre, d.canales, texto_formato(d.avanzado.formato)));
                });
            });
            asa
        })
        .inner;
        ui.horizontal(|ui| {
            if ui.checkbox(&mut d.silencio, "Silenciar").changed() {
                ordenes.push(OS::Silencio(d.id.clone(), d.silencio));
            }
            ui.spacing_mut().slider_width = 220.0;
            let mut v = (d.volumen * 100.0).round();
            if ui.add_enabled(!d.silencio, Slider::new(&mut v, 0.0..=100.0).step_by(1.0).fixed_decimals(0).suffix(" %")).changed() {
                d.volumen = v / 100.0;
                ordenes.push(OS::Volumen(d.id.clone(), d.volumen));
            }
            if let Some(b) = &mut d.balance {
                ui.add_space(8.0);
                suave(ui, "Izq.");
                ui.spacing_mut().slider_width = 90.0;
                let r = ui.add(Slider::new(b, -1.0..=1.0).show_value(false).trailing_fill(false)).on_hover_text("Balance. Doble clic para centrar");
                if r.double_clicked() {
                    *b = 0.0;
                } else if b.abs() < 0.06 {
                    *b = 0.0;
                }
                if r.changed() || r.double_clicked() {
                    ordenes.push(OS::Balance(d.id.clone(), *b));
                }
                suave(ui, "Der.");
            }
            if !d.salida {
                ui.add_space(8.0);
                let v = &mut d.avanzado;
                ui.checkbox(&mut v.escuchar, "Escuchar").on_hover_text("Oír este micrófono en tus auriculares o parlantes. Con parlantes puede acoplarse");
                // Si la salida guardada ya no está, Windows usa la predeterminada.
                let actual = salidas.iter().find(|s| s.0 == v.escuchar_por).map_or("Salida predeterminada", |s| &s.1);
                ui.push_id("por", |ui| {
                    ComboBox::from_id_salt("salida").width(190.0).truncate().selected_text(actual).show_ui(ui, |ui| {
                        ui.selectable_value(&mut v.escuchar_por, String::new(), "Salida predeterminada");
                        for (id, n) in salidas {
                            ui.selectable_value(&mut v.escuchar_por, id.clone(), n);
                        }
                    });
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(Button::selectable(abierto, "Opciones")).clicked() {
                    abierto = !abierto;
                    ui.data_mut(|m| m.insert_temp(clave, abierto));
                }
            });
        });
        if let Some(x) = &mut d.retorno {
            ui.horizontal(|ui| {
                ui.label("Tu voz en los auriculares").on_hover_text("El micrófono que los propios auriculares reproducen para ti. Los demás te siguen escuchando igual");
                if let Some(s) = &mut x.silencio
                    && ui.checkbox(s, "Silenciar").changed()
                {
                    ordenes.push(OS::SilenciarRetorno(d.id.clone(), *s));
                }
                if let Some(v) = &mut x.volumen {
                    ui.spacing_mut().slider_width = 160.0;
                    let mut t = (*v * 100.0).round();
                    if ui.add_enabled(x.silencio != Some(true), Slider::new(&mut t, 0.0..=100.0).step_by(1.0).fixed_decimals(0).suffix(" %")).changed() {
                        *v = t / 100.0;
                        ordenes.push(OS::Retorno(d.id.clone(), *v));
                    }
                }
            });
        }
        // Medidor en escala de decibelios (-60 a 0), que es como se percibe el volumen.
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
        ui.painter().rect_filled(r, 2, tema().fondo);
        let x = if nivel <= 0.001 { 0.0 } else { 1.0 + nivel.min(1.0).log10() / 3.0 };
        let c = if x > 0.95 { tema().flecha } else { tema().bien };
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * x, r.height())), 2, c);
        if abierto {
            opciones_audio(ui, d);
        }
        asa
    });
    let v = &d.avanzado;
    let cambios = [
        // La salida va antes que «escuchar», para que no suene un instante por otro lado.
        (v.escuchar_por != antes.escuchar_por).then(|| Opcion::EscucharPor(v.escuchar_por.clone())),
        (v.escuchar != antes.escuchar).then_some(Opcion::Escuchar(v.escuchar)),
        (v.formato != antes.formato).then_some(Opcion::Formato(v.formato.0, v.formato.1)),
        (v.exclusivo != antes.exclusivo).then_some(Opcion::Exclusivo(v.exclusivo)),
        (v.prioridad != antes.prioridad).then_some(Opcion::Prioridad(v.prioridad)),
        v.mejoras.filter(|_| v.mejoras != antes.mejoras).map(Opcion::Mejoras),
        v.sonoridad.filter(|_| v.sonoridad != antes.sonoridad).map(Opcion::Sonoridad),
        v.agc.filter(|_| v.agc != antes.agc).map(Opcion::Agc),
    ];
    ordenes.extend(cambios.into_iter().flatten().map(|o| OS::Opcion(d.id.clone(), o)));
    ui.add_space(4.0);
    (marco.response.rect, marco.inner)
}

fn texto_falla(f: &raton::Falla) -> String {
    match f {
        raton::Falla::Buscando => "Buscando el mouse…".into(),
        raton::Falla::NoHay => "No se encontró un mouse Logitech compatible.".into(),
        raton::Falla::Apagado => "El mouse está apagado o dormido. Muévelo para despertarlo.".into(),
        raton::Falla::Otra(t) => t.clone(),
    }
}

/// El valor admitido más cercano.
fn cercano(l: &[u16], v: u16) -> u16 {
    l.iter().copied().min_by_key(|x| x.abs_diff(v)).unwrap_or(v)
}

/// La combinación recién apretada; `Some(None)` si se canceló con Esc.
fn combinacion(i: &InputState) -> Option<Option<Vec<u16>>> {
    i.events.iter().find_map(|e| {
        let (t, m) = match e {
            // egui entrega estos tres atajos ya traducidos.
            Event::Copy => (b'C' as u16, Modifiers::CTRL),
            Event::Cut => (b'X' as u16, Modifiers::CTRL),
            Event::Paste(_) => (b'V' as u16, Modifiers::CTRL),
            Event::Key { key: Key::Escape, pressed: true, .. } => return Some(None),
            Event::Key { key, pressed: true, modifiers, .. } => (codigo(*key)?, *modifiers),
            _ => return None,
        };
        let mut l = Vec::new();
        l.extend(m.ctrl.then_some(0x11));
        l.extend(m.shift.then_some(0x10));
        l.extend(m.alt.then_some(0x12));
        l.push(t);
        Some(Some(l))
    })
}

fn codigo(k: Key) -> Option<u16> {
    let n = k.name();
    Some(match k {
        Key::Backspace => 0x08,
        Key::Tab => 0x09,
        Key::Enter => 0x0D,
        Key::Space => 0x20,
        Key::PageUp => 0x21,
        Key::PageDown => 0x22,
        Key::End => 0x23,
        Key::Home => 0x24,
        Key::ArrowLeft => 0x25,
        Key::ArrowUp => 0x26,
        Key::ArrowRight => 0x27,
        Key::ArrowDown => 0x28,
        Key::Insert => 0x2D,
        Key::Delete => 0x2E,
        _ if n.len() == 1 && n.as_bytes()[0].is_ascii_alphanumeric() => n.as_bytes()[0].to_ascii_uppercase() as u16,
        _ => 0x6F + n.strip_prefix('F')?.parse::<u16>().ok().filter(|f| (1..=24).contains(f))?,
    })
}

enum Carga {
    /// Porcentaje, si está cargando y ayuda.
    Hay(u8, bool, String),
    Nada(&'static str, String),
}

/// Dibuja las tarjetas en el orden elegido. Devuelve si hay que guardarlo.
fn lista_audio(ui: &mut Ui, lista: &mut [audio::Dispositivo], niveles: &[f32], probando: Option<&str>, guardado: &mut Vec<String>, ordenes: &mut Vec<OS>) -> bool {
    let mut guardar = false;
 for salida in [true, false] {
     ui.label(RichText::new(if salida { "Salidas de sonido" } else { "Micrófonos y entradas" }).size(15.0).color(tema().pluma));
     ui.add_space(2.0);
     let mut hay = false;
     let salidas: Vec<(String, String)> = lista.iter().filter(|d| d.salida).map(|d| (d.id.clone(), d.nombre.clone())).collect();
     let mut orden: Vec<usize> = (0..lista.len()).filter(|i| lista[*i].salida == salida).collect();
     // Los que nunca se movieron quedan al final, por nombre.
     orden.sort_by_key(|i| guardado.iter().position(|x| *x == lista[*i].id).unwrap_or(usize::MAX));
     let mut cajas: Vec<Rect> = Vec::new();
     let mut arrastrado = None;
     for (puesto, &i) in orden.iter().enumerate() {
         let d = &mut lista[i];
         hay = true;
         ui.push_id(&d.id.clone(), |ui| {
             let (caja, asa) = dispositivo(ui, d, niveles.get(i).copied().unwrap_or(0.0), probando == Some(d.id.as_str()), &salidas, ordenes);
             cajas.push(caja);
             if asa.dragged() || asa.drag_stopped() {
                 arrastrado = Some((puesto, asa.interact_pointer_pos(), asa.drag_stopped()));
             }
         });
     }
     if let Some((de, puntero, soltado)) = arrastrado {
         ui.painter().rect_stroke(cajas[de], 8, Stroke::new(2.0, tema().pluma), StrokeKind::Inside);
         if let Some(a) = puntero.map(|p| destino(&cajas, de, p.y)).filter(|a| *a != de) {
             let movido = orden.remove(de);
             orden.insert(a, movido);
             let ids: Vec<String> = orden.iter().map(|i| lista[*i].id.clone()).collect();
             // Los desconectados conservan su lugar relativo, por si vuelven.
             guardado.retain(|x| !ids.contains(x));
             guardado.extend(ids);
         }
         if soltado {
             guardar = true;
         }
     }
     if !hay {
         suave(ui, "No hay ninguno conectado.");
     }
     ui.add_space(8.0);
 }
    guardar
}

/// Puesto al que va la tarjeta `de` con el puntero en `y`. Solo cambia al pasar el centro
/// de otra, para que no salte de un lado a otro entre tarjetas de distinta altura.
fn destino(cajas: &[Rect], de: usize, y: f32) -> usize {
    let mut a = de;
    while a + 1 < cajas.len() && y > cajas[a + 1].center().y {
        a += 1;
    }
    while a > 0 && a <= de && y < cajas[a - 1].center().y {
        a -= 1;
    }
    a
}

fn texto_formato((bits, hz): (u16, u32)) -> String {
    format!("{bits} bits, {} kHz", hz as f32 / 1000.0)
}

fn opciones_audio(ui: &mut Ui, d: &mut audio::Dispositivo) {
    ui.add_space(8.0);
    let v = &mut d.avanzado;
    ui.horizontal(|ui| {
        ui.label("Formato");
        ComboBox::from_id_salt("formato").width(170.0).selected_text(texto_formato(v.formato)).show_ui(ui, |ui| {
            for f in &v.formatos {
                ui.selectable_value(&mut v.formato, *f, texto_formato(*f));
            }
        });
        suave(ui, "Al cambiarlo, el sonido puede cortarse un instante.");
    });
    if let Some(m) = &mut v.mejoras {
        ui.checkbox(m, "Mejoras de audio").on_hover_text("Efectos que Windows o el fabricante aplican al sonido");
    }
    if let Some(s) = &mut v.sonoridad {
        ui.add_enabled(v.mejoras == Some(true), Checkbox::new(s, "Igualar el volumen")).on_hover_text("Acerca los sonidos bajos a los fuertes. Necesita las mejoras de audio");
    }
    if let Some(g) = &mut v.agc {
        ui.checkbox(g, "Ganancia automática del micrófono").on_hover_text("El micrófono sube o baja solo según cuánto hables");
    }
    ui.checkbox(&mut v.exclusivo, "Permitir que un programa use el dispositivo en exclusiva");
    ui.add_enabled(v.exclusivo, Checkbox::new(&mut v.prioridad, "Dar prioridad a los programas en modo exclusivo"));
    ui.add_space(4.0);
    if ui.button("Propiedades en Windows").on_hover_text("Ecualizador y efectos propios del fabricante, si este dispositivo los tiene").clicked() {
        let destino = format!("mmsys.cpl,,{},general", d.id);
        if let Err(e) = std::process::Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", &destino]).spawn() {
            eprintln!("No se pudieron abrir las propiedades: {e}");
        }
    }
}

fn b_vel(i: usize) -> f64 {
    [1.0, 2.0, 5.0, 15.0, 30.0][i]
}

fn microfono(ui: &mut Ui, a: &mut Ajustes) {
    tarjeta(ui, "Niveles", |ui| {
        porcentaje(ui, "Nivel del micrófono", &mut a.niveles[Nivel::Mic as usize]);
        porcentaje(ui, "Escuchar tu propia voz", &mut a.niveles[Nivel::Retorno as usize]);
    });
    tarjeta(ui, "Puerta de ruido", |ui| {
        opciones(ui, &mut a.puerta, &[(0, "Streaming"), (1, "Noche"), (2, "Casa"), (3, "Torneo")]);
        suave(ui, match a.puerta {
            0 => "La más suave: deja pasar casi todo.",
            1 => "Para hablar en voz baja en un lugar silencioso.",
            2 => "Filtra el ruido habitual de una casa.",
            _ => "La más estricta, para lugares ruidosos.",
        });
    });
    tarjeta(ui, "Tono de la voz", |ui| opciones(ui, &mut a.eq_mic, &[(0, "Brillante"), (1, "Aireado"), (2, "Cálido")]));
}

fn mezcla(ui: &mut Ui, a: &mut Ajustes, actual: u8) {
    tarjeta(ui, "Balance entre chat y juego", |ui| {
        ui.horizontal(|ui| {
            suave(ui, "Chat");
            ui.spacing_mut().slider_width = 340.0;
            ui.add(Slider::new(&mut a.balance, 0..=255).show_value(false));
            suave(ui, "Juego");
        });
        suave(ui, &format!(
            "Este es el valor inicial. Con los botones de los auriculares está ahora en {} % juego.",
            (actual as f32 / 2.55).round()
        ));
    });
    tarjeta(ui, "Salida de stream", |ui| {
        suave(ui, "Lo que escucha tu audiencia por el puerto de stream de la base.");
        porcentaje(ui, "Juego", &mut a.niveles[Nivel::StreamJuego as usize]);
        porcentaje(ui, "Chat", &mut a.niveles[Nivel::StreamChat as usize]);
        porcentaje(ui, "Micrófono", &mut a.niveles[Nivel::StreamMic as usize]);
        porcentaje(ui, "Entrada auxiliar", &mut a.niveles[Nivel::StreamAux as usize]);
    });
}

fn base(ui: &mut Ui, a: &mut Ajustes, fw: &(String, String), conectada: bool) {
    tarjeta(ui, "Avisos", |ui| {
        porcentaje(ui, "Volumen de los avisos", &mut a.avisos);
    });
    tarjeta(ui, "Apagado automático", |ui| {
        let o: Vec<_> = a50::APAGADOS.iter().map(|m| (*m, format!("{m} min"))).collect();
        let o: Vec<_> = o.iter().map(|(m, t)| (*m, t.as_str())).collect();
        opciones(ui, &mut a.apagado, &o);
        suave(ui, "La base acepta y recuerda este valor, pero en algunas unidades no tiene efecto.");
    });
    tarjeta(ui, "Firmware", |ui| {
        let dato = |s: &str| if s.is_empty() { "Enciende los auriculares para verlo".to_string() } else { s.to_string() };
        ui.label(format!("Base: {}", if conectada { dato(&fw.0) } else { "sin conexión".into() }));
        ui.label(format!("Auriculares: {}", dato(&fw.1)));
        suave(ui, "Esta app no actualiza el firmware: una actualización fallida puede inutilizar los A50.");
    });
}

fn curva(ui: &mut Ui, p: &mut Preset) {
    const DB: f32 = 12.0;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 230.0), Sense::click_and_drag());
    let (lo, hi) = (20f32.ln(), 20_000f32.ln());
    let x = |hz: f32| r.left() + (hz.ln() - lo) / (hi - lo) * r.width();
    let y = |db: f32| r.center().y - db / DB * r.height() / 2.0;
    let punto = |b: &a50::Banda| pos2(x(b.frecuencia as f32), y(b.ganancia as f32));

    let id = ui.scope_id().with("banda");
    if resp.drag_started() || resp.clicked() {
        let origen = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
        let i = origen.and_then(|m| (0..5).min_by(|a, b| punto(&p.bandas[*a]).distance(m).total_cmp(&punto(&p.bandas[*b]).distance(m))));
        ui.data_mut(|d| d.insert_temp(id, i.unwrap_or(0)));
    }
    if resp.dragged()
        && let (Some(m), Some(i)) = (resp.interact_pointer_pos(), ui.data(|d| d.get_temp::<usize>(id)))
    {
        let hz = (lo + (m.x - r.left()) / r.width() * (hi - lo)).exp();
        p.bandas[i].frecuencia = (hz as u16).clamp(a50::FREC_MIN, a50::FREC_MAX);
        let db = (r.center().y - m.y) / (r.height() / 2.0) * DB;
        p.bandas[i].ganancia = (db.round() as i32).clamp(-a50::GANANCIA_MAX, a50::GANANCIA_MAX);
    }

    let g = ui.painter_at(r);
    g.rect(r, 8, tema().panel, Stroke::new(1.0, tema().borde), StrokeKind::Inside);
    for db in [-6, 0, 6] {
        g.hline(r.x_range(), y(db as f32), Stroke::new(1.0, if db == 0 { tema().suave.gamma_multiply(0.5) } else { tema().borde }));
        g.text(pos2(r.left() + 6.0, y(db as f32) - 2.0), Align2::LEFT_BOTTOM, format!("{db:+} dB"), FontId::proportional(11.0), tema().suave);
    }
    for (hz, t) in [(100.0, "100"), (1000.0, "1k"), (10_000.0, "10k")] {
        g.vline(x(hz), r.y_range(), Stroke::new(1.0, tema().borde));
        g.text(pos2(x(hz) + 4.0, r.bottom() - 4.0), Align2::LEFT_BOTTOM, t, FontId::proportional(11.0), tema().suave);
    }
    let linea = (0..=220)
        .map(|i| {
            let hz = (lo + (hi - lo) * i as f32 / 220.0).exp();
            pos2(x(hz), y(eq::respuesta_db(&p.bandas, hz)))
        })
        .collect();
    g.line(linea, Stroke::new(2.5, tema().pluma));
    for (i, b) in p.bandas.iter().enumerate() {
        g.circle(punto(b), 9.0, tema().panel, Stroke::new(2.0, tema().flecha));
        g.text(punto(b), Align2::CENTER_CENTER, i + 1, FontId::proportional(11.0), tema().texto);
    }
    resp.on_hover_cursor(CursorIcon::Grab);
}

/// Un control de la cámara. Devuelve si cambió.
fn control(ui: &mut Ui, p: &mut camara::Prop) -> bool {
    let k = &DEFS[p.def];
    let mut cambio = false;
    ui.horizontal(|ui| {
        ui.label(k.nombre);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if p.admite_auto && p.admite_manual {
                cambio |= ui.checkbox(&mut p.auto, "Auto").changed();
            }
        });
    });
    match (k.clave, p.min, p.max) {
        ("parpadeo", ..) => {
            ui.horizontal(|ui| {
                for (v, t) in [(0, "Sin filtro"), (1, "50 Hz"), (2, "60 Hz")] {
                    if (p.min..=p.max).contains(&v) {
                        cambio |= ui.selectable_value(&mut p.valor, v, t).changed();
                    }
                }
            });
            suave(ui, "Si la imagen parpadea con luz artificial, prueba la otra opción.");
        }
        (_, 0, 1) => {
            let mut b = p.valor != 0;
            if ui.checkbox(&mut b, "Activada").changed() {
                p.valor = b as i32;
                cambio = true;
            }
        }
        _ => {
            ui.spacing_mut().slider_width = ui.available_width() - 74.0;
            let mut s = Slider::new(&mut p.valor, p.min..=p.max).step_by(p.paso as f64);
            match k.clave {
                "blancos" => s = s.suffix(" K"),
                "zoom" if p.min == 100 => s = s.suffix(" %"),
                // La exposición UVC es log2 de segundos.
                "exposicion" => {
                    s = s.custom_formatter(|v, _| if v < 0.0 { format!("1/{:.0} s", 2f64.powf(-v)) } else { format!("{:.0} s", 2f64.powf(v)) });
                }
                _ => {}
            }
            cambio |= ui.add_enabled(!p.auto, s).changed();
        }
    }
    ui.add_space(6.0);
    cambio
}

fn fila(ui: &mut Ui, t: &str, w: impl FnOnce(&mut Ui) -> bool) -> bool {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(210.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(210.0);
            ui.label(t);
        });
        ui.spacing_mut().slider_width = 300.0;
        w(ui)
    })
    .inner
}

fn porcentaje(ui: &mut Ui, t: &str, v: &mut u8) {
    fila(ui, t, |ui| ui.add(Slider::new(v, 0..=100).suffix(" %")).changed());
}

fn opciones(ui: &mut Ui, v: &mut u8, o: &[(u8, &str)]) {
    ui.horizontal(|ui| {
        for (x, t) in o {
            if ui.add(Button::selectable(*v == *x, *t).min_size(vec2(90.0, 30.0))).clicked() {
                *v = *x;
            }
        }
    });
}

fn tarjeta(ui: &mut Ui, titulo: &str, f: impl FnOnce(&mut Ui)) {
    Frame::new().fill(tema().panel).stroke(Stroke::new(1.0, tema().borde)).corner_radius(8).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(titulo).size(15.0).strong());
        ui.add_space(6.0);
        f(ui);
    });
    ui.add_space(10.0);
}

fn suave(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).color(tema().suave).size(13.0));
}

fn principal(t: &str) -> Button<'_> {
    Button::new(RichText::new(t).color(tema().sobre_pluma).strong()).fill(tema().pluma)
}

fn estilo(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    ctx.all_styles_mut(|s| {
        for f in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(f, FontId::proportional(14.5));
        }
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(11.0, 5.0);
        let v = &mut s.visuals;
        // Todo sale del tema: con uno claro, los campos y las marcas también tienen que verse.
        let aclarar = |k: f32| tema().boton.lerp_to_gamma(tema().texto, k);
        for (w, k) in [(&mut v.widgets.inactive, 0.0), (&mut v.widgets.hovered, 0.1), (&mut v.widgets.active, 0.18), (&mut v.widgets.open, 0.05)] {
            (w.bg_fill, w.weak_bg_fill) = (aclarar(k), aclarar(k));
            w.fg_stroke.color = tema().texto;
        }
        if tema().clave == PERSONAL {
            v.extreme_bg_color = tema().fondo.lerp_to_gamma(tema().texto, 0.12);
            v.window_stroke.color = tema().borde;
        }
        v.panel_fill = tema().fondo;
        v.window_fill = tema().panel;
        v.override_text_color = Some(tema().texto);
        v.selection.bg_fill = tema().elegido;
        v.selection.stroke = Stroke::new(1.0, tema().texto);
        v.slider_trailing_fill = true;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = 6.into();
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn destino_al_arrastrar() {
        let c: Vec<Rect> = (0..4).map(|i| Rect::from_min_size(pos2(0.0, i as f32 * 100.0), vec2(10.0, 90.0))).collect();
        // Centros en 45, 145, 245 y 345.
        assert_eq!(destino(&c, 1, 150.0), 1);
        assert_eq!(destino(&c, 1, 240.0), 1);
        assert_eq!(destino(&c, 1, 250.0), 2);
        assert_eq!(destino(&c, 1, 999.0), 3);
        assert_eq!(destino(&c, 1, 40.0), 0);
        assert_eq!(destino(&c, 3, -50.0), 0);
        assert_eq!(destino(&c, 0, -50.0), 0);
    }

    /// Arrastra la tercera salida al primer puesto con dispositivos ficticios.
    #[test]
    fn arrastrar_cambia_el_orden() {
        let nuevo = |id: &str, salida| audio::Dispositivo { id: id.into(), nombre: id.into(), salida, ..Default::default() };
        let mut lista = vec![nuevo("a", true), nuevo("b", true), nuevo("c", true), nuevo("m", false)];
        // "x" está desconectado: no debe perderse.
        let mut orden = vec!["x".to_string()];
        let mut ordenes = Vec::new();
        let ctx = Context::default();
        let mut cuadro = |eventos: Vec<Event>, orden: &mut Vec<String>| {
            let entrada = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 900.0))), events: eventos, ..Default::default() };
            let mut guardar = false;
            let mut salida = ctx.run_ui(entrada, |ui| guardar |= lista_audio(ui, &mut lista, &[], None, orden, &mut ordenes));
            // Sin tarjeta gráfica no hay a dónde aplicar las texturas.
            salida.textures_delta.clear();
            guardar
        };
        let boton = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        cuadro(vec![], &mut orden);
        cuadro(vec![], &mut orden);
        // Los puntos del asa están a la izquierda; se busca su altura probando hacia abajo.
        let mut y = 20.0;
        while y < 600.0 {
            let p = pos2(22.0, y);
            let antes: Vec<String> = if orden.len() > 1 { orden[1..].to_vec() } else { ["a", "b", "c"].map(String::from).to_vec() };
            cuadro(vec![Event::PointerMoved(p)], &mut orden);
            cuadro(vec![boton(p, true)], &mut orden);
            cuadro(vec![Event::PointerMoved(pos2(22.0, y - 10.0))], &mut orden);
            cuadro(vec![Event::PointerMoved(pos2(22.0, 0.0))], &mut orden);
            let guardo = cuadro(vec![boton(pos2(22.0, 0.0), false)], &mut orden);
            cuadro(vec![], &mut orden);
            if orden.len() > 1 && orden[1..] != antes {
                assert!(guardo, "al soltar debe guardarse");
                // Sube de una vez al primer puesto y el resto conserva su orden.
                let mut esperado = antes.clone();
                esperado.retain(|x| *x != orden[1]);
                esperado.insert(0, orden[1].clone());
                assert_eq!(orden[1..], esperado);
                if orden[1] == "c" {
                    break;
                }
            }
            y += 8.0;
        }
        assert_eq!((orden.len(), &*orden[0], &*orden[1]), (4, "x", "c"));
        assert!(ordenes.is_empty(), "mover una tarjeta no cambia el audio: {ordenes:?}");
    }

    #[test]
    fn grabar_combinaciones() {
        let leer = |e: Event| {
            let c = Context::default();
            let mut r = None;
            let mut o = c.run_ui(RawInput { events: vec![e], ..Default::default() }, |ui| r = ui.input(combinacion));
            o.textures_delta.clear();
            r
        };
        let tecla = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        assert_eq!(leer(tecla(Key::K, Modifiers::CTRL | Modifiers::SHIFT)), Some(Some(vec![0x11, 0x10, 0x4B])));
        assert_eq!(leer(tecla(Key::F13, Modifiers::NONE)), Some(Some(vec![0x7C])));
        assert_eq!(leer(tecla(Key::Num5, Modifiers::ALT)), Some(Some(vec![0x12, 0x35])));
        assert_eq!(leer(Event::Copy), Some(Some(vec![0x11, 0x43])));
        assert_eq!(leer(tecla(Key::Escape, Modifiers::NONE)), Some(None));
        assert_eq!(leer(Event::PointerGone), None);
    }
}
