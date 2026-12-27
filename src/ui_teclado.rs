//! Página de teclado: teclas, macros, mapa de calor y prueba de velocidad.

use super::*;
use crate::teclas::{self, Ajustes as Teclado, Captura, Capturado, Macro, Repetir, Tecla};
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy)]
enum Pestana {
    Teclas,
    Macros,
    Calor,
    Velocidad,
}

/// Para qué se pidió una captura.
#[derive(PartialEq, Clone, Copy)]
enum Destino {
    Elegir,
    Tecla(Tecla),
    Boton(u8),
}

pub struct Pagina {
    pestana: Pestana,
    elegida: Option<Tecla>,
    destino: Option<Destino>,
    /// Texto a medio escribir para una tecla o botón.
    texto: Option<(Destino, String)>,
    /// Macro que se está grabando, por posición.
    graba: Option<usize>,
    abierta: Option<usize>,
    numerico: bool,
    brillo: Option<u8>,
    color: [u8; 3],
    prueba: Prueba,
}

impl Pagina {
    pub fn nueva(cual: Option<&str>) -> Self {
        let pestana = match cual {
            Some("macros") => Pestana::Macros,
            Some("calor") => Pestana::Calor,
            Some("velocidad") => Pestana::Velocidad,
            _ => Pestana::Teclas,
        };
        let mut prueba = Prueba::nueva(30, semilla());
        if cual == Some("velocidad") {
            prueba.ejemplo();
        }
        Self { pestana, elegida: (cual == Some("teclado")).then_some(0x3A), destino: None, texto: None, graba: None, abierta: (cual == Some("macros")).then_some(0), numerico: true, brillo: None, color: [tema().pluma.r(), tema().pluma.g(), tema().pluma.b()], prueba }
    }
}

/// Teclado ISO completo: (tecla, posición x, fila, ancho), en unidades de una tecla.
fn plano(numerico: bool) -> Vec<(Tecla, f32, f32, f32)> {
    let mut r = Vec::new();
    let mut fila = |y: f32, mut x: f32, l: &[(Tecla, f32)]| {
        for (t, w) in l {
            // El cero es un hueco.
            if *t != 0 {
                r.push((*t, x, y, *w));
            }
            x += w;
        }
    };
    fila(0.0, 0.0, &[(1, 1.0), (0, 1.0), (0x3B, 1.0), (0x3C, 1.0), (0x3D, 1.0), (0x3E, 1.0), (0, 0.5), (0x3F, 1.0), (0x40, 1.0), (0x41, 1.0), (0x42, 1.0), (0, 0.5), (0x43, 1.0), (0x44, 1.0), (0x57, 1.0), (0x58, 1.0)]);
    let seguidas = |desde: Tecla, n: Tecla| (desde..desde + n).map(|t| (t, 1.0));
    let mut l = vec![(0x29, 1.0)];
    l.extend(seguidas(2, 12));
    l.push((0x0E, 2.0));
    fila(1.3, 0.0, &l);
    l = vec![(0x0F, 1.5)];
    l.extend(seguidas(0x10, 12));
    l.push((0x1C, 1.5));
    fila(2.3, 0.0, &l);
    l = vec![(0x3A, 1.75)];
    l.extend(seguidas(0x1E, 11));
    l.push((0x2B, 1.0));
    fila(3.3, 0.0, &l);
    l = vec![(0x2A, 1.25), (0x56, 1.0)];
    l.extend(seguidas(0x2C, 10));
    l.push((0x36, 2.75));
    fila(4.3, 0.0, &l);
    fila(5.3, 0.0, &[(0x1D, 1.25), (0x15B, 1.25), (0x38, 1.25), (0x39, 6.25), (0x138, 1.25), (0x15C, 1.25), (0x15D, 1.25), (0x11D, 1.25)]);
    let x = 15.25;
    fila(0.0, x, &[(0x137, 1.0), (0x46, 1.0), (0x45, 1.0)]);
    fila(1.3, x, &[(0x152, 1.0), (0x147, 1.0), (0x149, 1.0)]);
    fila(2.3, x, &[(0x153, 1.0), (0x14F, 1.0), (0x151, 1.0)]);
    fila(4.3, x + 1.0, &[(0x148, 1.0)]);
    fila(5.3, x, &[(0x14B, 1.0), (0x150, 1.0), (0x14D, 1.0)]);
    if numerico {
        let x = 18.5;
        fila(1.3, x, &[(0x145, 1.0), (0x135, 1.0), (0x37, 1.0), (0x4A, 1.0)]);
        fila(2.3, x, &[(0x47, 1.0), (0x48, 1.0), (0x49, 1.0), (0x4E, 1.0)]);
        fila(3.3, x, &[(0x4B, 1.0), (0x4C, 1.0), (0x4D, 1.0)]);
        fila(4.3, x, &[(0x4F, 1.0), (0x50, 1.0), (0x51, 1.0), (0x11C, 1.0)]);
        fila(5.3, x, &[(0x52, 2.0), (0x53, 1.0)]);
    }
    r
}

/// Rótulo corto, para que entre en la tecla dibujada.
fn rotulo(t: Tecla) -> String {
    match t {
        0x0E => "Borrar".into(),
        0x3A => "Bloq".into(),
        0x36 => "Mayús".into(),
        0x11D => "Ctrl".into(),
        0x15B | 0x15C => "Win".into(),
        0x138 => "AltGr".into(),
        0x137 => "Impr".into(),
        0x46 => "Despl".into(),
        0x145 => "Num".into(),
        0x147 => "Ini".into(),
        0x148 => "Arr".into(),
        0x14B => "Izq".into(),
        0x14D => "Der".into(),
        0x150 => "Aba".into(),
        0x149 => "RePg".into(),
        0x151 => "AvPg".into(),
        0x152 => "Ins".into(),
        0x153 => "Supr".into(),
        0x11C => "Intro".into(),
        0x47..=0x53 | 0x37 | 0x135 => teclas::nombre(t).trim_start_matches("Num ").into(),
        _ => teclas::nombre(t),
    }
}

/// Dibuja el teclado y devuelve la tecla tocada. `pintar` da el fondo, el texto y la ayuda.
fn dibujar(ui: &mut Ui, numerico: bool, elegida: Option<Tecla>, pintar: impl Fn(Tecla) -> (Color32, Color32, String)) -> Option<Tecla> {
    let ancho = if numerico { 22.5 } else { 18.25 };
    let u = (ui.available_width() / ancho).min(44.0);
    let (caja, _) = ui.allocate_exact_size(vec2(u * ancho, u * 6.3), Sense::hover());
    let mut tocada = None;
    for (t, x, y, w) in plano(numerico) {
        let r = Rect::from_min_size(caja.min + vec2(x, y) * u, vec2(w, 1.0) * u).shrink(1.5);
        let resp = ui.interact(r, Id::unique(("tecla", t)), Sense::click());
        let (fondo, texto, ayuda) = pintar(t);
        let borde = if elegida == Some(t) {
            Stroke::new(2.0, tema().pluma)
        } else if resp.hovered() {
            Stroke::new(1.0, tema().suave)
        } else {
            Stroke::new(1.0, tema().borde)
        };
        ui.painter().rect(r, 5, fondo, borde, StrokeKind::Inside);
        let s = rotulo(t);
        let tam = if s.chars().count() == 1 { 13.0 } else { 9.5 };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, s, FontId::proportional(tam), texto);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, teclas::nombre(t)));
        if resp.on_hover_text(ayuda).clicked() {
            tocada = Some(t);
        }
    }
    tocada
}

fn mezclar(a: Color32, b: Color32, k: f32) -> Color32 {
    let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// De frío a caliente. `k` va de 0 a 1.
fn color_calor(k: f32) -> Color32 {
    if k < 0.5 { mezclar(tema().fondo, tema().pluma, k * 1.6) } else { mezclar(mezclar(tema().fondo, tema().pluma, 0.8), tema().flecha, (k - 0.5) * 2.0) }
}

fn miles(n: u64) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| (i > 0 && (s.len() - i).is_multiple_of(3)).then_some('.').into_iter().chain([c])).collect()
}

/// Día, mes y año de una fecha en segundos desde 1970 (algoritmo de Howard Hinnant).
fn fecha(s: u64) -> String {
    let z = (s / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{}/{}/{}", doy - (153 * mp + 2) / 5 + 1, m, yoe + era * 400 + (m <= 2) as i64)
}

impl App {
    /// Guarda y pone en marcha lo elegido.
    fn poner_teclado(&mut self, nuevo: Teclado) {
        if nuevo == self.cfg.teclado {
            return;
        }
        self.cfg.teclado = nuevo;
        self.guardar_cfg();
        if !self.motor.aplicar(&self.cfg.teclado) {
            self.aviso = Some("Windows no dejó escuchar el teclado. Cierra y abre la app; si sigue, revisa el antivirus".into());
        }
    }

    pub(super) fn teclado(&mut self, ui: &mut Ui) {
        let mut nuevo = self.cfg.teclado.clone();
        self.recibir_captura(&mut nuevo);
        self.motor.mostrar(true);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Teclado").size(20.0).strong());
            let nombres = self.auriculares.vista.lock().unwrap().teclados.clone();
            suave(ui, &if nombres.is_empty() { "Funciona con cualquier teclado".into() } else { nombres.join(" · ") });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (p, t) in [(Pestana::Teclas, "Teclas"), (Pestana::Macros, "Macros"), (Pestana::Calor, "Mapa de calor"), (Pestana::Velocidad, "Velocidad")] {
                if ui.add_sized([120.0, 30.0], Button::selectable(self.tec.pestana == p, t)).clicked() && self.tec.pestana != p {
                    self.dejar_captura(&mut nuevo);
                    self.tec.pestana = p;
                }
            }
        });
        ui.add_space(8.0);
        let m = self.motor.mirar();
        if m.pausado {
            ui.horizontal(|ui| {
                ui.colored_label(tema().mal, "Las asignaciones están en pausa (Ctrl + Alt + F12)");
                if ui.button("Reanudar").clicked() {
                    self.motor.pausar(false);
                }
            });
            ui.add_space(6.0);
        }
        if self.tec.pestana == Pestana::Velocidad {
            self.velocidad(ui);
        } else {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.tec.pestana {
                Pestana::Teclas => self.asignar(ui, &mut nuevo, &m),
                Pestana::Macros => self.macros(ui, &mut nuevo, &m),
                _ => self.calor(ui, &mut nuevo, &m),
            });
        }
        self.poner_teclado(nuevo);
    }

    fn recibir_captura(&mut self, nuevo: &mut Teclado) {
        let Some(c) = self.motor.tomar() else { return };
        match (c, self.tec.destino.take()) {
            (Capturado::Tecla(t), _) => self.tec.elegida = Some(t),
            (Capturado::Combinacion(l), Some(Destino::Tecla(t))) => drop(nuevo.teclas.insert(t, Accion::Teclas(l))),
            (Capturado::Combinacion(l), Some(Destino::Boton(b))) => drop(nuevo.raton.insert(b, Accion::Teclas(l))),
            _ => {}
        }
    }

    /// Termina lo que se estuviera grabando, al cambiar de página o de pestaña.
    fn dejar_captura(&mut self, nuevo: &mut Teclado) {
        if let Some(i) = self.tec.graba.take() {
            let p = self.motor.grabado();
            if let Some(m) = nuevo.macros.get_mut(i).filter(|_| !p.is_empty()) {
                m.pasos = p;
            }
        }
        if self.tec.destino.take().is_some() {
            self.motor.capturar(None);
        }
        self.tec.texto = None;
    }

    pub(super) fn salir_de_teclado(&mut self) {
        let mut nuevo = self.cfg.teclado.clone();
        self.dejar_captura(&mut nuevo);
        self.poner_teclado(nuevo);
        self.motor.mostrar(false);
        self.motor.reposar();
    }

    fn capturar(&mut self, d: Destino) {
        self.tec.destino = Some(d);
        let c = if d == Destino::Elegir { Captura::Tecla } else { Captura::Combinacion };
        if !self.motor.capturar(Some(c)) {
            self.tec.destino = None;
            self.aviso = Some("Windows no dejó escuchar el teclado".into());
        }
    }

    /// Controles para elegir qué hace una tecla o un botón. `None` en el resultado: lo de siempre.
    fn elegir(&mut self, ui: &mut Ui, d: Destino, actual: Option<&Accion>, macros: &[Macro]) -> Option<Option<Accion>> {
        let mut r = None;
        if self.tec.destino == Some(d) {
            ui.colored_label(tema().pluma, "Aprieta la tecla o combinación…");
            if ui.button("Cancelar").clicked() {
                self.tec.destino = None;
                self.motor.capturar(None);
            }
            return None;
        }
        if let Some((q, t)) = &mut self.tec.texto
            && *q == d
        {
            ui.add(TextEdit::singleline(t).hint_text("Texto que se escribirá").desired_width(260.0)).on_hover_text("Queda guardado sin cifrar: no pongas contraseñas");
            if ui.add_enabled(!t.is_empty(), Button::new("Listo")).clicked() {
                r = Some(Some(Accion::Texto(std::mem::take(t))));
                self.tec.texto = None;
            } else if ui.button("Cancelar").clicked() {
                self.tec.texto = None;
            }
            return r;
        }
        let nombre = actual.map_or("Lo de siempre".into(), Accion::nombre);
        ComboBox::from_id_salt(("accion", format!("{:?}", origen(d)))).width(220.0).height(420.0).truncate().selected_text(nombre).show_ui(ui, |ui| {
            let mut op = |ui: &mut Ui, a: Option<Accion>, t: String| {
                if ui.selectable_label(actual == a.as_ref(), t).clicked() {
                    r = Some(a);
                }
            };
            op(ui, None, "Lo de siempre".into());
            op(ui, Some(Accion::Nada), Accion::Nada.nombre());
            if !macros.is_empty() {
                suave(ui, "Macros");
                for m in macros {
                    op(ui, Some(Accion::Macro(m.nombre.clone())), m.nombre.clone());
                }
            }
            suave(ui, "Mouse");
            for n in 3..=5 {
                op(ui, Some(Accion::Clic(n)), Accion::Clic(n).nombre());
            }
            let mut grupo = "";
            for (g, _, t) in ATAJOS {
                if g != grupo {
                    grupo = g;
                    suave(ui, g);
                }
                let a = Accion::Teclas(t.to_vec());
                let n = a.nombre();
                op(ui, Some(a), n);
            }
        });
        if ui.button("Otra tecla…").on_hover_text("Aprieta la tecla o combinación que quieres que haga").clicked() {
            self.capturar(d);
        }
        if ui.button("Texto…").clicked() {
            let t = if let Some(Accion::Texto(t)) = actual { t.clone() } else { String::new() };
            self.tec.texto = Some((d, t));
        }
        if ui.button("Programa…").clicked()
            && let Some(p) = rfd::FileDialog::new().set_title("Programa o archivo para abrir").pick_file()
        {
            r = Some(Some(Accion::Abrir(p)));
        }
        if actual.is_some() && ui.button("Restablecer").clicked() {
            r = Some(None);
        }
        r
    }

    /// Botones laterales y rueda, para mouses que no manejan sus propios botones.
    pub(super) fn botones_generales(&mut self, ui: &mut Ui, titulo: &str) {
        let mut nuevo = self.cfg.teclado.clone();
        self.recibir_captura(&mut nuevo);
        tarjeta(ui, titulo, |ui| {
            for (b, n) in [(3, "Clic de la rueda"), (4, "Lateral trasero"), (5, "Lateral delantero")] {
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(vec2(150.0, 22.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_width(150.0);
                        ui.label(n);
                    });
                    let actual = nuevo.raton.get(&b).cloned();
                    match self.elegir(ui, Destino::Boton(b), actual.as_ref(), &nuevo.macros) {
                        Some(Some(a)) => drop(nuevo.raton.insert(b, a)),
                        Some(None) => drop(nuevo.raton.remove(&b)),
                        None => {}
                    }
                });
            }
            suave(ui, "Se aplica a cualquier mouse conectado, desde Windows.");
            segundo_plano(ui, &mut nuevo, |t| !t.raton.is_empty());
        });
        self.poner_teclado(nuevo);
    }

    fn asignar(&mut self, ui: &mut Ui, nuevo: &mut Teclado, m: &teclas::Mirada) {
        ui.horizontal(|ui| {
            suave(ui, "Toca una tecla del dibujo para cambiar lo que hace.");
            if self.tec.destino == Some(Destino::Elegir) {
                ui.colored_label(tema().pluma, "Aprieta la tecla en tu teclado…");
                if ui.button("Cancelar").clicked() {
                    self.tec.destino = None;
                    self.motor.capturar(None);
                }
            } else if ui.button("Buscarla apretándola").on_hover_text("Sirve también para teclas que no están en el dibujo").clicked() {
                self.capturar(Destino::Elegir);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.checkbox(&mut self.tec.numerico, "Teclado numérico"));
        });
        let toque = dibujar(ui, self.tec.numerico, self.tec.elegida, |t| {
            let a = nuevo.teclas.get(&t);
            let fondo = if m.abajo.contains(&t) { mezclar(tema().panel, tema().pluma, 0.45) } else if a.is_some() { tema().elegido } else { tema().panel };
            (fondo, tema().texto, a.map_or(teclas::nombre(t), |a| format!("{}: {}", teclas::nombre(t), a.nombre())))
        });
        if let Some(t) = toque {
            self.dejar_captura(nuevo);
            self.tec.elegida = Some(t);
        }
        ui.add_space(8.0);
        if let Some(t) = self.tec.elegida {
            tarjeta(ui, &format!("Tecla {}", teclas::nombre(t)), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let actual = nuevo.teclas.get(&t).cloned();
                    match self.elegir(ui, Destino::Tecla(t), actual.as_ref(), &nuevo.macros) {
                        Some(Some(a)) => drop(nuevo.teclas.insert(t, a)),
                        Some(None) => drop(nuevo.teclas.remove(&t)),
                        None => {}
                    }
                });
            });
        }
        if !nuevo.teclas.is_empty() {
            tarjeta(ui, "Teclas cambiadas", |ui| {
                let mut quitar = None;
                for (t, a) in &nuevo.teclas {
                    fila(ui, &teclas::nombre(*t), |ui| {
                        ui.add(Label::new(a.nombre()).truncate());
                        if ui.small_button("Quitar").clicked() {
                            quitar = Some(*t);
                        }
                        false
                    });
                }
                if let Some(t) = quitar {
                    nuevo.teclas.remove(&t);
                }
                segundo_plano(ui, nuevo, |t| !t.teclas.is_empty());
                self.con_windows(ui);
                suave(ui, "Ctrl + Alt + F12 pausa todo, por si una tecla cambiada molesta. No funciona dentro de programas abiertos como administrador, y algunos juegos pueden ignorarlo.");
            });
        }
        self.luces(ui);
    }

    pub(super) fn con_windows(&mut self, ui: &mut Ui) {
        if ui.checkbox(&mut self.inicio, "Aplicar al iniciar Windows").on_hover_text("Vale para la cámara, el mouse, las teclas y las tabletas").changed()
            && let Err(x) = config::iniciar_con_windows(self.inicio)
        {
            self.inicio = !self.inicio;
            self.aviso = Some(format!("No se pudo cambiar el inicio con Windows: {x}"));
        }
    }

    /// Luces de los teclados Razer conocidos.
    fn luces(&mut self, ui: &mut Ui) {
        let (t, error) = {
            let v = self.razer.vista.lock().unwrap();
            (v.teclado.clone(), v.error.clone())
        };
        let Some(t) = t else { return };
        tarjeta(ui, &t.nombre, |ui| {
            if let Some(b) = t.bateria {
                ui.label(format!("Batería: {b} %"));
            }
            let Some(brillo) = t.brillo else {
                suave(ui, "Las luces de este modelo no se pueden manejar desde aquí. Las teclas y las macros sí.");
                return;
            };
            fila(ui, "Brillo", |ui| {
                let mut v = self.tec.brillo.unwrap_or(brillo) as f32 / 2.55;
                let r = ui.add(Slider::new(&mut v, 0.0..=100.0).fixed_decimals(0).suffix(" %"));
                if r.changed() {
                    self.tec.brillo = Some((v * 2.55).round() as u8);
                }
                if (r.drag_stopped() || (r.changed() && !r.dragged()))
                    && let Some(b) = self.tec.brillo.take()
                {
                    let mut v = self.razer.vista.lock().unwrap();
                    if let Some(t) = &mut v.teclado {
                        t.brillo = Some(b);
                    }
                    self.razer.enviar(razer::Orden::Brillo(b));
                }
                false
            });
            fila(ui, "Color", |ui| {
                let mut efecto = None;
                ui.color_edit_button_srgb(&mut self.tec.color);
                if ui.button("Color fijo").clicked() {
                    efecto = Some(razer::Efecto::Fijo(self.tec.color));
                }
                if ui.button("Espectro").clicked() {
                    efecto = Some(razer::Efecto::Espectro);
                }
                if ui.button("Apagar").clicked() {
                    efecto = Some(razer::Efecto::Apagado);
                }
                if let Some(e) = efecto {
                    self.razer.enviar(razer::Orden::Efecto(e));
                }
                false
            });
            if let Some(e) = error {
                ui.colored_label(tema().mal, e);
            }
        });
    }

    fn macros(&mut self, ui: &mut Ui, nuevo: &mut Teclado, m: &teclas::Mirada) {
        ui.horizontal(|ui| {
            suave(ui, "Graba una secuencia de teclas y después asígnala a una tecla o a un botón del mouse.");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(self.tec.graba.is_none(), principal("Nueva macro")).clicked() {
                    let n = (1..).map(|n| format!("Macro {n}")).find(|n| nuevo.macros.iter().all(|m| m.nombre != *n)).unwrap();
                    nuevo.macros.push(Macro { nombre: n, ..Default::default() });
                    self.tec.abierta = Some(nuevo.macros.len() - 1);
                }
            });
        });
        ui.add_space(6.0);
        let mut borrar = None;
        for i in 0..nuevo.macros.len() {
            let usos: Vec<String> = {
                let a = Accion::Macro(nuevo.macros[i].nombre.clone());
                let t = nuevo.teclas.iter().filter(|x| *x.1 == a).map(|x| teclas::nombre(*x.0));
                let b = nuevo.raton.iter().filter(|x| *x.1 == a).map(|x| Accion::Clic(*x.0).nombre());
                let c = self.cfg.raton.botones.iter().filter(|x| *x.1 == a).map(|_| "mouse".to_string());
                t.chain(b).chain(c).collect()
            };
            let graba = self.tec.graba == Some(i);
            Frame::new().fill(tema().panel).stroke(Stroke::new(1.0, if graba { tema().pluma } else { tema().borde })).corner_radius(8).inner_margin(12).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    self.nombre_macro(ui, nuevo, i);
                    let x = &mut nuevo.macros[i];
                    if graba {
                        ui.colored_label(tema().pluma, format!("Grabando: {} pasos", m.grabado));
                        if ui.add(principal("Terminar")).clicked() {
                            let p = self.motor.grabado();
                            self.tec.graba = None;
                            if !p.is_empty() {
                                x.pasos = p;
                            }
                        }
                        return;
                    }
                    if ui.add_enabled(self.tec.graba.is_none(), Button::new(if x.pasos.is_empty() { "Grabar" } else { "Grabar de nuevo" })).clicked() {
                        // Sin foco, escribir la macro no aprieta botones de esta ventana.
                        soltar_foco(ui);
                        if self.motor.capturar(Some(Captura::Macro)) {
                            self.tec.graba = Some(i);
                        } else {
                            self.aviso = Some("Windows no dejó escuchar el teclado".into());
                        }
                    }
                    let nombre = |r| match r {
                        Repetir::UnaVez => "Una vez",
                        Repetir::Mantener => "Mientras se mantiene",
                        Repetir::Alternar => "Hasta apretar otra vez",
                    };
                    ComboBox::from_id_salt(("repetir", i)).width(180.0).selected_text(nombre(x.repetir)).show_ui(ui, |ui| {
                        for r in [Repetir::UnaVez, Repetir::Mantener, Repetir::Alternar] {
                            ui.selectable_value(&mut x.repetir, r, nombre(r));
                        }
                    });
                    let abierta = self.tec.abierta == Some(i);
                    if ui.add(Button::selectable(abierta, format!("{} pasos", x.pasos.len()))).clicked() {
                        self.tec.abierta = (!abierta).then_some(i);
                    }
                    if ui.button("Borrar").clicked() {
                        borrar = Some(i);
                    }
                });
                if graba {
                    soltar_foco(ui);
                    suave(ui, "Escribe la secuencia. Se guardan las teclas y las pausas entre ellas; no la uses para contraseñas.");
                    return;
                }
                suave(ui, &if usos.is_empty() { "Sin asignar: elige una tecla en «Teclas» o un botón en «Mouse».".into() } else { format!("La usa: {}", usos.join(", ")) });
                if self.tec.abierta == Some(i) && !nuevo.macros[i].pasos.is_empty() {
                    pasos(ui, &mut nuevo.macros[i]);
                }
            });
            ui.add_space(8.0);
        }
        if nuevo.macros.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| suave(ui, "Todavía no hay macros."));
        }
        if let Some(i) = borrar {
            let a = Accion::Macro(nuevo.macros.remove(i).nombre);
            nuevo.teclas.retain(|_, x| *x != a);
            nuevo.raton.retain(|_, x| *x != a);
            self.tec.abierta = None;
            self.cambiar_en_mouse(&a, None);
        }
    }

    fn nombre_macro(&mut self, ui: &mut Ui, nuevo: &mut Teclado, i: usize) {
        let clave = Id::unique(("nombre_macro", i));
        let viejo = nuevo.macros[i].nombre.clone();
        let mut t = ui.data(|d| d.get_temp::<String>(clave)).unwrap_or(viejo.clone());
        let r = ui.add_enabled(self.tec.graba.is_none(), TextEdit::singleline(&mut t).desired_width(150.0).char_limit(40));
        if r.has_focus() || r.lost_focus() {
            ui.data_mut(|d| d.insert_temp(clave, t.clone()));
        }
        if !r.lost_focus() {
            return;
        }
        ui.data_mut(|d| d.remove::<String>(clave));
        let t = t.trim().to_string();
        // Las asignaciones apuntan al nombre: no puede haber dos iguales.
        if t.is_empty() || nuevo.macros.iter().any(|m| m.nombre == t) {
            return;
        }
        let (a, b) = (Accion::Macro(viejo), Accion::Macro(t.clone()));
        nuevo.teclas.values_mut().chain(nuevo.raton.values_mut()).filter(|x| **x == a).for_each(|x| *x = b.clone());
        nuevo.macros[i].nombre = t;
        self.cambiar_en_mouse(&a, Some(b));
    }

    /// Mantiene al día los botones del G309 que usan una macro renombrada o borrada.
    fn cambiar_en_mouse(&mut self, a: &Accion, b: Option<Accion>) {
        let mapa = &mut self.cfg.raton.botones;
        if !mapa.values().any(|x| x == a) {
            return;
        }
        match b {
            Some(b) => mapa.values_mut().filter(|x| *x == a).for_each(|x| *x = b.clone()),
            None => mapa.retain(|_, x| x != a),
        }
        self.guardar_cfg();
        self.raton.enviar(if self.cfg.raton == Default::default() { raton::Orden::PerfilDelMouse } else { raton::Orden::Aplicar(self.cfg.raton.clone()) });
    }

    fn calor(&mut self, ui: &mut Ui, nuevo: &mut Teclado, m: &teclas::Mirada) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut nuevo.calor, "Contar las teclas que aprieto");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.checkbox(&mut self.tec.numerico, "Teclado numérico");
            });
        });
        suave(ui, "Se guarda solo cuántas veces apretaste cada tecla, en este PC. Nunca lo que escribes ni en qué orden.");
        if nuevo.calor {
            segundo_plano(ui, nuevo, |t| t.calor);
        }
        ui.add_space(8.0);
        let c = &m.calor;
        let total: u64 = c.teclas.values().sum();
        let maximo = c.teclas.values().copied().max().unwrap_or(0).max(1) as f32;
        dibujar(ui, self.tec.numerico, None, |t| {
            let n = c.teclas.get(&t).copied().unwrap_or(0);
            // La raíz deja ver también las teclas de uso medio.
            let k = (n as f32 / maximo).sqrt();
            let texto = if k > 0.45 { tema().sobre_pluma } else { tema().texto };
            let ayuda = format!("{}: {} veces ({:.1} %)", teclas::nombre(t), miles(n), n as f32 * 100.0 / total.max(1) as f32);
            (if n == 0 { tema().panel } else { color_calor(k) }, texto, ayuda)
        });
        ui.add_space(10.0);
        if total == 0 {
            suave(ui, if nuevo.calor { "Todavía no hay datos: usa el teclado y vuelve." } else { "Activa el conteo para empezar." });
            return;
        }
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(260.0);
                ui.label(RichText::new(miles(total)).size(26.0).strong().color(tema().pluma));
                suave(ui, &format!("pulsaciones desde el {}", fecha(c.desde)));
                ui.add_space(8.0);
                let clave = Id::unique("borrar_calor");
                if ui.data(|d| d.get_temp::<bool>(clave)).unwrap_or(false) {
                    ui.label("¿Borrar todo el conteo?");
                    ui.horizontal(|ui| {
                        if ui.button("Sí, borrar").clicked() {
                            self.motor.borrar_calor();
                            ui.data_mut(|d| d.remove::<bool>(clave));
                        }
                        if ui.button("No").clicked() {
                            ui.data_mut(|d| d.remove::<bool>(clave));
                        }
                    });
                } else if ui.button("Empezar de cero").clicked() {
                    ui.data_mut(|d| d.insert_temp(clave, true));
                }
            });
            let mut l: Vec<_> = c.teclas.iter().collect();
            l.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            Grid::new("mas_usadas").num_columns(3).spacing(vec2(14.0, 5.0)).show(ui, |ui| {
                for (t, n) in l.into_iter().take(8) {
                    ui.label(teclas::nombre(*t));
                    let (r, _) = ui.allocate_exact_size(vec2(260.0, 12.0), Sense::hover());
                    ui.painter().rect_filled(r, 3, tema().panel);
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width() * *n as f32 / maximo, r.height())), 3, color_calor((*n as f32 / maximo).sqrt()));
                    ui.label(miles(*n));
                    ui.end_row();
                }
            });
        });
    }

    fn velocidad(&mut self, ui: &mut Ui) {
        let p = &mut self.tec.prueba;
        soltar_foco(ui);
        let ahora = Instant::now();
        let mut reiniciar = None;
        for e in ui.input(|i| i.events.clone()) {
            match e {
                Event::Text(t) => t.chars().for_each(|c| p.escribir(c, ahora)),
                Event::Key { key: Key::Backspace, pressed: true, modifiers, .. } => p.borrar(modifiers.ctrl),
                Event::Key { key: Key::Escape, pressed: true, .. } => reiniciar = Some(p.dura),
                _ => {}
            }
        }
        if p.termino(ahora) && !p.anotada {
            p.anotada = true;
            let (v, _) = p.resultado(p.dura as f32);
            let mejor = self.cfg.marcas.get(&p.dura).copied().unwrap_or(0);
            p.marca = v > mejor;
            if p.marca {
                self.cfg.marcas.insert(p.dura, v);
                self.guardar_cfg();
            }
        }
        let p = &mut self.tec.prueba;
        ui.horizontal(|ui| {
            for d in [15, 30, 60, 120] {
                if ui.selectable_label(p.dura == d, format!("{d} s")).clicked() {
                    reiniciar = Some(d);
                }
            }
            if ui.button("Otro texto").on_hover_text("También con Esc").clicked() {
                reiniciar = Some(p.dura);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(m) = self.cfg.marcas.get(&p.dura) {
                    suave(ui, &format!("Tu mejor marca en {} s: {m} palabras por minuto", p.dura));
                }
            });
        });
        ui.add_space(14.0);
        let pasado = p.pasado(ahora);
        let (v, precision) = p.resultado(if p.termino(ahora) { p.dura as f32 } else { pasado });
        ui.horizontal(|ui| {
            let mut dato = |t: String, n: &str| {
                ui.vertical(|ui| {
                    ui.set_width(170.0);
                    ui.label(RichText::new(t).size(30.0).strong().color(tema().pluma));
                    suave(ui, n);
                });
            };
            dato(format!("{}", (p.dura as f32 - pasado).max(0.0).ceil() as u32), "segundos");
            dato(if pasado < 1.0 { "–".into() } else { v.to_string() }, "palabras por minuto");
            dato(if p.golpes == 0 { "–".into() } else { format!("{precision} %") }, "precisión");
        });
        ui.add_space(14.0);
        Frame::new().fill(tema().panel).stroke(Stroke::new(1.0, tema().borde)).corner_radius(8).inner_margin(20).show(ui, |ui| {
            ui.set_width(ui.available_width());
            p.dibujar(ui);
        });
        ui.add_space(12.0);
        if p.termino(ahora) {
            if p.marca {
                ui.colored_label(tema().bien, RichText::new("¡Nueva mejor marca!").size(17.0).strong());
            }
            let mut f: Vec<_> = p.fallos.iter().collect();
            f.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            if !f.is_empty() {
                let l: Vec<_> = f.iter().take(6).map(|(c, n)| format!("{} ({n})", if **c == ' ' { "espacio".into() } else { c.to_string() })).collect();
                ui.label(format!("Donde más fallaste: {}", l.join(", ")));
            }
            suave(ui, "Aprieta Esc para probar otra vez.");
        } else if p.inicio.is_none() {
            suave(ui, "Empieza a escribir: el tiempo arranca con la primera letra. Una palabra son cinco letras correctas.");
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if let Some(d) = reiniciar {
            self.tec.prueba = Prueba::nueva(d, semilla());
        }
    }

    // ---------- Mouse Razer ----------

    /// Mouse Razer. Devuelve si había uno para mostrar.
    pub(super) fn mouse_razer(&mut self, ui: &mut Ui) -> bool {
        let (e, mudo, error) = {
            let v = self.razer.vista.lock().unwrap();
            (v.raton.clone(), v.mudo.clone(), v.error.clone())
        };
        let Some(e) = e else {
            let Some(n) = mudo else { return false };
            ui.label(RichText::new(n).size(20.0).strong());
            suave(ui, "Está conectado pero no contesta. Muévelo para despertarlo y, si tienes Synapse abierto, ciérralo.");
            ui.add_space(8.0);
            return true;
        };
        ui.label(RichText::new(&e.nombre).size(20.0).strong());
        ui.add_space(8.0);
        if let Some(t) = error {
            ui.colored_label(tema().mal, t);
            ui.add_space(6.0);
        }
        tarjeta(ui, "Sensibilidad", |ui| {
            let clave = Id::unique("dpi_razer");
            let mut v = ui.data(|m| m.get_temp::<u16>(clave)).unwrap_or(e.dpi);
            let mut poner = None;
            fila(ui, "DPI", |ui| {
                let r = ui.add(Slider::new(&mut v, 100..=e.dpi_max).logarithmic(true));
                v = (v + 25) / 50 * 50;
                if r.drag_stopped() || (r.changed() && !r.dragged()) {
                    poner = Some(v);
                    ui.data_mut(|m| m.remove::<u16>(clave));
                } else if r.dragged() {
                    ui.data_mut(|m| m.insert_temp(clave, v));
                }
                false
            });
            fila(ui, "Valores rápidos", |ui| {
                for d in raton::DPI_RAPIDOS.into_iter().filter(|d| *d <= e.dpi_max) {
                    if ui.selectable_label(e.dpi == d, d.to_string()).clicked() {
                        poner = Some(d);
                    }
                }
                false
            });
            if let Some(d) = poner.filter(|d| *d != e.dpi) {
                if let Some(r) = &mut self.razer.vista.lock().unwrap().raton {
                    r.dpi = d;
                }
                self.razer.enviar(razer::Orden::Dpi(d));
            }
        });
        tarjeta(ui, "Frecuencia de respuesta", |ui| {
            fila(ui, "Envíos por segundo", |ui| {
                for h in e.hzs {
                    if ui.selectable_label(e.hz == *h, format!("{h} Hz")).clicked() && e.hz != *h {
                        self.razer.enviar(razer::Orden::Hz(*h));
                    }
                }
                false
            });
            suave(ui, "Más frecuencia es más fluido; menos, gasta menos batería. El mouse recuerda estos cambios.");
        });
        true
    }

    // ---------- Auriculares conectados ----------

    /// Los que están conectados ahora. Los inalámbricos apagados no cuentan.
    pub(super) fn lista_auriculares(&self) -> Vec<auriculares::Auricular> {
        let usb = self.auriculares.vista.lock().unwrap().lista.clone();
        let mut l = if self.simulado {
            usb
        } else {
            let salidas: Vec<String> = self.audio.vista.lock().unwrap().lista.iter().filter(|d| d.salida).map(|d| d.nombre.clone()).collect();
            auriculares::juntar(&usb, salidas.into_iter())
        };
        l.retain(|a| !a.apagado);
        l
    }

    pub(super) fn conectados(&mut self, ui: &mut Ui) {
        let l = self.lista_auriculares();
        ui.label(RichText::new("Auriculares").size(20.0).strong());
        ui.add_space(8.0);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for a in &l {
                tarjeta(ui, &a.nombre, |ui| {
                    if let Some(b) = a.bateria {
                        bateria(ui, b);
                    }
                    if ui.button("Abrir").clicked() {
                        self.pagina = if a.a50 { super::Pagina::Ecualizador } else { super::Pagina::Sonido };
                        self.auricular = a.nombre.clone();
                        // Que se vea en el menú lo que se acaba de abrir.
                        self.cfg.plegados.remove("Auriculares");
                        self.cfg.plegados.remove(&a.nombre);
                    }
                });
            }
            tarjeta(ui, if l.is_empty() { "No hay ninguno conectado" } else { "¿Falta alguno?" }, |ui| {
                suave(ui, "Aparecen acá y en el menú al conectarlos, de cualquier marca. Los inalámbricos, también encendidos. Los ASTRO A50, con el interruptor de la base en PC.");
                suave(ui, "Los económicos suelen presentarse a Windows sin su marca. Si uno no aparece, igual puedes manejarlos en «Sonido de Windows».");
            });
        });
    }

    pub(super) fn estado_auricular(&mut self, ui: &mut Ui) {
        let error = self.auriculares.vista.lock().unwrap().error.clone();
        ui.label(RichText::new(&self.auricular).size(20.0).strong());
        ui.add_space(8.0);
        if let Some(e) = error {
            ui.colored_label(tema().mal, e);
        }
        let Some(a) = self.lista_auriculares().into_iter().find(|a| a.nombre == self.auricular) else { return };
        tarjeta(ui, "Batería y voz propia", |ui| {
            if let Some(b) = a.bateria {
                bateria(ui, b);
            }
            if a.voz {
                fila(ui, "Oír tu propia voz", |ui| {
                    for (n, t) in [(0, "Nada"), (30, "Poco"), (60, "Medio"), (100, "Mucho")] {
                        if ui.button(t).clicked() {
                            self.auriculares.voz(&a.nombre, n);
                        }
                    }
                    false
                });
            }
            let t = RichText::new("Logitech: datos de HeadsetControl").size(9.0).color(tema().suave.gamma_multiply(0.7));
            ui.add(Hyperlink::from_label_and_url(t, "https://github.com/Sapd/HeadsetControl"));
        });
    }
}

fn bateria(ui: &mut Ui, (p, carga): (u8, bool)) {
    fila(ui, "Batería", |ui| {
        ui.add(ProgressBar::new(p as f32 / 100.0).desired_width(200.0).fill(if p <= 20 && !carga { tema().mal } else { tema().bien.gamma_multiply(0.75) }).text(format!("{p} %{}", if carga { ", cargando" } else { "" })));
        false
    });
}

fn origen(d: Destino) -> (u8, u16) {
    match d {
        Destino::Elegir => (0, 0),
        Destino::Tecla(t) => (1, t),
        Destino::Boton(b) => (2, b as u16),
    }
}

fn soltar_foco(ui: &Ui) {
    ui.ctx().memory_mut(|m| {
        if let Some(f) = m.focused() {
            m.surrender_focus(f);
        }
    });
}

fn segundo_plano(ui: &mut Ui, t: &mut Teclado, hay: impl Fn(&Teclado) -> bool) {
    if hay(t) {
        let mut fondo = !t.solo_ventana;
        if ui.checkbox(&mut fondo, "Que siga con la ventana cerrada").on_hover_text("Deja un proceso liviano sin ventana, para teclas, botones y conteo").changed() {
            t.solo_ventana = !fondo;
        }
    }
}

fn pasos(ui: &mut Ui, m: &mut Macro) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Quitar pausas").clicked() {
            m.pasos.iter_mut().for_each(|p| p.espera = 0);
        }
        if ui.button("Pausas de 30 ms").clicked() {
            m.pasos.iter_mut().for_each(|p| p.espera = 30);
        }
        suave(ui, &format!("Dura {:.1} s", m.pasos.iter().map(|p| p.espera as f32).sum::<f32>() / 1000.0));
    });
    let mut quitar = None;
    ScrollArea::vertical().id_salt(("pasos", &m.nombre)).max_height(230.0).auto_shrink([false, true]).show(ui, |ui| {
        Grid::new(("pasos", &m.nombre)).num_columns(4).spacing(vec2(16.0, 4.0)).show(ui, |ui| {
            for (i, p) in m.pasos.iter_mut().enumerate() {
                ui.add(DragValue::new(&mut p.espera).range(0..=60_000).speed(2).suffix(" ms")).on_hover_text("Espera antes de este paso");
                ui.colored_label(if p.abajo { tema().bien } else { tema().suave }, if p.abajo { "Aprieta" } else { "Suelta" });
                ui.label(crate::acciones::nombre_tecla(p.tecla));
                if ui.small_button("Quitar").on_hover_text("Quita la pulsación completa").clicked() {
                    quitar = Some(i);
                }
                ui.end_row();
            }
        });
    });
    if let Some(i) = quitar {
        quitar_paso(&mut m.pasos, i);
    }
}

/// Quita un paso junto con su pareja, para que ninguna tecla quede apretada.
fn quitar_paso(l: &mut Vec<teclas::Paso>, i: usize) {
    let p = l[i];
    let pareja = if p.abajo { (i + 1..l.len()).find(|j| l[*j].tecla == p.tecla && !l[*j].abajo) } else { (0..i).rev().find(|j| l[*j].tecla == p.tecla && l[*j].abajo) };
    let mut n = 0;
    l.retain(|_| {
        n += 1;
        n - 1 != i && Some(n - 1) != pareja
    });
}

// ---------- Prueba de velocidad ----------

const PALABRAS: &str = "de que la el en y los se un por con no una su para es al lo como más pero sus le ya este sí porque esta entre cuando muy sin sobre también me hasta hay donde quien desde todo nos durante todos uno les ni contra otros ese eso ante ellos esto antes algunos qué unos yo otro otras otra él tanto esa estos mucho nada poco ella estar estas algo nosotros mi tus casa tiempo vida mundo día año hombre mujer parte lugar trabajo semana mes agua noche tarde mañana ciudad calle puerta mesa libro papel mano ojo cabeza camino tierra cielo sol luna estrella viento lluvia fuego árbol flor bosque río mar playa montaña perro gato pájaro caballo comida pan leche fruta café música canción baile juego amigo familia hermano madre padre niño escuela clase lápiz pregunta respuesta idea palabra historia cuento carta número grande pequeño nuevo viejo bueno malo mejor peor alto bajo largo corto fuerte débil rápido lento claro oscuro blanco negro rojo verde azul feliz triste fácil difícil abrir cerrar comer beber dormir correr caminar saltar volar mirar escuchar hablar decir hacer tener poder querer saber pensar sentir vivir jugar cantar leer escribir comprar vender llegar salir entrar volver buscar encontrar perder ganar ayudar esperar empezar terminar siempre nunca ahora luego pronto aquí allí cerca lejos arriba abajo dentro fuera";
/// Letras por renglón.
const RENGLON: usize = 58;

struct Prueba {
    dura: u16,
    palabras: Vec<&'static str>,
    /// Primera palabra de cada renglón.
    renglones: Vec<usize>,
    escrito: Vec<String>,
    inicio: Option<Instant>,
    golpes: u32,
    bien: u32,
    fallos: std::collections::BTreeMap<char, u32>,
    anotada: bool,
    marca: bool,
}

fn semilla() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1
}

impl Prueba {
    fn nueva(dura: u16, mut s: u64) -> Self {
        let todas: Vec<&str> = PALABRAS.split(' ').collect();
        let mut palabras: Vec<&str> = Vec::new();
        // Alcanza para 250 palabras por minuto.
        while palabras.len() < dura as usize * 250 / 60 + 20 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let p = todas[(s >> 16) as usize % todas.len()];
            if palabras.last() != Some(&p) {
                palabras.push(p);
            }
        }
        let mut renglones = vec![0];
        let mut n = 0;
        for (i, p) in palabras.iter().enumerate() {
            let l = p.chars().count() + 1;
            if n + l > RENGLON {
                renglones.push(i);
                n = 0;
            }
            n += l;
        }
        Self { dura, palabras, renglones, escrito: vec![String::new()], inicio: None, golpes: 0, bien: 0, fallos: Default::default(), anotada: false, marca: false }
    }

    /// Una prueba a medio hacer, para revisar la interfaz.
    fn ejemplo(&mut self) {
        let hace = Instant::now() - Duration::from_secs(12);
        for (i, p) in self.palabras.clone().iter().take(11).enumerate() {
            for (j, c) in p.chars().enumerate() {
                self.escribir(if i == 4 && j == 1 { 'x' } else { c }, hace);
            }
            self.escribir(' ', hace);
        }
    }

    fn pasado(&self, ahora: Instant) -> f32 {
        self.inicio.map_or(0.0, |i| (ahora - i).as_secs_f32().min(self.dura as f32))
    }

    fn termino(&self, ahora: Instant) -> bool {
        self.pasado(ahora) >= self.dura as f32
    }

    fn escribir(&mut self, c: char, ahora: Instant) {
        if self.termino(ahora) || c.is_control() {
            return;
        }
        let i = self.escrito.len() - 1;
        let actual = &mut self.escrito[i];
        if c == ' ' && actual.is_empty() {
            return;
        }
        self.inicio.get_or_insert(ahora);
        // Lo esperado después de la última letra es el espacio.
        let esperado = self.palabras[i].chars().nth(actual.chars().count()).unwrap_or(' ');
        self.golpes += 1;
        if c == esperado {
            self.bien += 1;
        } else {
            *self.fallos.entry(esperado).or_default() += 1;
        }
        if c != ' ' {
            if actual.chars().count() < 24 {
                actual.push(c);
            }
        } else if self.escrito.len() < self.palabras.len() {
            self.escrito.push(String::new());
        }
    }

    fn borrar(&mut self, palabra: bool) {
        let i = self.escrito.len() - 1;
        if self.escrito[i].is_empty() {
            // Solo se vuelve atrás a una palabra equivocada.
            if i > 0 && self.escrito[i - 1] != self.palabras[i - 1] {
                self.escrito.pop();
            }
        } else if palabra {
            self.escrito[i].clear();
        } else {
            self.escrito[i].pop();
        }
    }

    /// Palabras por minuto y precisión. Cuentan las palabras completas y bien escritas.
    fn resultado(&self, segundos: f32) -> (u16, u32) {
        let n = self.escrito.len();
        let mut letras = 0;
        for (i, e) in self.escrito.iter().enumerate() {
            if i + 1 < n {
                letras += if *e == self.palabras[i] { e.chars().count() + 1 } else { 0 };
            } else if self.palabras[i].starts_with(e.as_str()) {
                letras += e.chars().count();
            }
        }
        let v = letras as f32 / 5.0 / (segundos.max(1.0) / 60.0);
        (v.round() as u16, if self.golpes == 0 { 100 } else { self.bien * 100 / self.golpes })
    }

    fn dibujar(&self, ui: &mut Ui) {
        let i = self.escrito.len() - 1;
        let renglon = self.renglones.partition_point(|r| *r <= i) - 1;
        let desde = renglon.saturating_sub(1);
        let tam = (ui.available_width() / RENGLON as f32 / 0.56).min(24.0);
        let fuente = FontId::monospace(tam);
        for r in desde..desde + 3 {
            let mut t = text::LayoutJob::default();
            let mut poner = |c: char, color: Color32, aqui: bool| {
                let underline = if aqui { Stroke::new(2.5, tema().pluma) } else { Stroke::NONE };
                t.append(&c.to_string(), 0.0, TextFormat { font_id: fuente.clone(), color, underline, ..Default::default() });
            };
            let fin = self.renglones.get(r + 1).copied().unwrap_or(self.palabras.len());
            for k in self.renglones.get(r).copied().unwrap_or(fin)..fin {
                let e: Vec<char> = self.escrito.get(k).map(|e| e.chars().collect()).unwrap_or_default();
                let p: Vec<char> = self.palabras[k].chars().collect();
                for (j, c) in p.iter().enumerate() {
                    let color = match e.get(j) {
                        Some(x) if x == c => tema().texto,
                        Some(_) => tema().mal,
                        None if k < i => tema().mal,
                        None => tema().suave.gamma_multiply(0.75),
                    };
                    poner(*c, color, k == i && j == e.len());
                }
                // Las letras de más ocupan el espacio: el renglón no se corre.
                if e.len() > p.len() { poner('·', tema().mal, false) } else { poner(' ', tema().suave, k == i && e.len() == p.len()) }
            }
            ui.label(t);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn velocidad() {
        let b = Instant::now();
        let mut p = Prueba::nueva(60, 77);
        for w in p.palabras.clone().iter().take(20) {
            w.chars().for_each(|c| p.escribir(c, b));
            p.escribir(' ', b);
        }
        let letras: usize = p.palabras.iter().take(20).map(|w| w.chars().count() + 1).sum();
        assert_eq!(p.resultado(60.0), ((letras as f32 / 5.0).round() as u16, 100));
        // Un error baja la precisión, y corregirlo devuelve la palabra.
        let antes = p.resultado(60.0).0;
        p.escribir('#', b);
        assert!(p.resultado(60.0).1 < 100);
        p.borrar(false);
        assert_eq!(p.resultado(60.0).0, antes);
        // Pasado el tiempo no se acepta nada más.
        let n = p.golpes;
        p.escribir('a', b + Duration::from_secs(61));
        assert_eq!(p.golpes, n);
        assert!(p.termino(b + Duration::from_secs(60)));
    }

    #[test]
    fn borrar_vuelve_solo_a_palabras_malas() {
        let b = Instant::now();
        let mut p = Prueba::nueva(15, 5);
        p.escribir('#', b);
        p.escribir(' ', b);
        p.borrar(false);
        assert_eq!(p.escrito, ["#"]);
    }

    #[test]
    fn teclado_dibujado() {
        for n in [true, false] {
            let l = plano(n);
            let mut t: Vec<Tecla> = l.iter().map(|x| x.0).collect();
            t.sort();
            t.dedup();
            assert_eq!(t.len(), l.len(), "teclas repetidas");
            let cajas: Vec<Rect> = l.iter().map(|(_, x, y, w)| Rect::from_min_size(pos2(*x, *y), vec2(*w, 1.0)).shrink(0.05)).collect();
            for (i, a) in cajas.iter().enumerate() {
                assert!(cajas[i + 1..].iter().all(|b| !a.intersects(*b)), "se pisa {}", teclas::nombre(l[i].0));
                assert!(a.right() <= if n { 22.5 } else { 18.25 });
            }
        }
        assert!(plano(true).iter().all(|x| x.0 & !(teclas::EXT | 0xFF) == 0));
    }

    #[test]
    fn fechas_y_miles() {
        assert_eq!(fecha(0), "1/1/1970");
        assert_eq!(fecha(1_798_156_800), "25/12/2026");
        assert_eq!([7, 1000, 1_234_567].map(miles), ["7", "1.000", "1.234.567"]);
    }

    #[test]
    fn quitar_deja_la_macro_pareja() {
        let p = |tecla, abajo| teclas::Paso { tecla, abajo, espera: 0 };
        let mut l = vec![p(1, true), p(2, true), p(2, false), p(1, false)];
        quitar_paso(&mut l, 3);
        assert_eq!(l, [p(2, true), p(2, false)]);
    }
}
