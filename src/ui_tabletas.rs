//! Página de tabletas gráficas.

use super::*;
use crate::actualizar::VERSION;
use crate::tabletas::{self, Ajustes as Tab, DESCARGAS, Modelo, Modo, Pantalla, Tableta};

/// Un trazo de la hoja de prueba: lugar dentro de la hoja y presión.
type Trazo = Vec<(Vec2, f32)>;

#[derive(Default)]
pub struct Pagina {
    /// Botón, tecla o lado de una rueda que espera su combinación.
    grabando: Option<Que>,
    buscar: String,
    programas: Option<Vec<(String, std::path::PathBuf)>>,
    trazos: Vec<Trazo>,
    /// Última presión recibida; `None` si no llega ninguna.
    presion: Option<f32>,
    /// La mayor de la prueba, y cuándo llegó el último toque del lápiz.
    mayor: f32,
    /// El lápiz apoyó dentro de la hoja. Flotando también manda movimientos, sin presión: no son trazos.
    apoyado: bool,
    toque: Option<std::time::Instant>,
    pantallas: Vec<Pantalla>,
    miradas: Option<std::time::Instant>,
    copiado: Option<std::time::Instant>,
    /// Imagen de la pantalla elegida, y la que va llegando de otro hilo.
    imagen: Option<(Pantalla, TextureHandle)>,
    llega: std::sync::Arc<std::sync::Mutex<Llegada>>,
}

#[derive(Default)]
struct Llegada {
    pedida: Option<(Pantalla, std::time::Instant)>,
    ocupada: bool,
    lista: Option<(Pantalla, ColorImage)>,
}

impl Pagina {
    /// Lo que muestra esa pantalla, renovado cada segundo mientras se mira la página.
    fn ver(&mut self, ctx: &Context, p: &Pantalla, simulado: bool) -> Option<TextureId> {
        let mut l = self.llega.lock().unwrap();
        if let Some((de, i)) = l.lista.take() {
            match &mut self.imagen {
                Some((antes, t)) => {
                    t.set(i, TextureOptions::LINEAR);
                    *antes = de;
                }
                None => self.imagen = Some((de, ctx.load_texture("pantalla", i, TextureOptions::LINEAR))),
            }
        }
        let cada = std::time::Duration::from_secs(1);
        if !l.ocupada && l.pedida.as_ref().is_none_or(|(q, t)| t.elapsed() >= if q == p { cada } else { cada / 4 }) {
            l.pedida = Some((p.clone(), std::time::Instant::now()));
            l.ocupada = true;
            let (p, ctx, llega) = (p.clone(), ctx.clone(), self.llega.clone());
            std::thread::spawn(move || {
                let i = if simulado { Some(de_muestra()) } else { tabletas::captura(&p) };
                let mut l = llega.lock().unwrap();
                l.ocupada = false;
                if let Some((w, h, b)) = i {
                    l.lista = Some((p, ColorImage::from_rgba_unmultiplied([w, h], &b)));
                }
                drop(l);
                ctx.request_repaint();
            });
        }
        ctx.request_repaint_after(cada);
        // La de otra pantalla no sirve: mejor nada.
        self.imagen.as_ref().filter(|i| i.0 == *p).map(|i| i.1.id())
    }
}

/// En el modo simulado no se mira la pantalla de nadie: una ventana sobre un fondo, para ver el giro.
fn de_muestra() -> (usize, usize, Vec<u8>) {
    let (w, h) = (320usize, 180usize);
    let b = (0..w * h).flat_map(|i| {
        let (x, y) = (i % w, i / w);
        match (x, y) {
            (_, 168..) => [28, 32, 44, 255],
            (30..200, 24..36) => [70, 120, 190, 255],
            (30..200, 36..120) => [235, 236, 240, 255],
            _ => [40 + (y / 3) as u8, 90 + (x / 6) as u8, 130, 255],
        }
    });
    (w, h, b.collect())
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Que {
    Boton(u8),
    Tecla(u8),
    Rueda(u8, usize),
}

fn datos(m: &Modelo) -> String {
    let mut t = format!("{:.0} × {:.0} mm · {} niveles de presión", m.ancho, m.alto, m.presion + 1);
    for (n, uno, varios) in [(m.botones as usize, "botón en el lápiz", "botones en el lápiz"), (m.teclas as usize, "tecla", "teclas"), (m.ruedas.len(), "rueda", "ruedas")] {
        match n {
            0 => {}
            1 => t += &format!(" · 1 {uno}"),
            n => t += &format!(" · {n} {varios}"),
        }
    }
    t
}

/// La tableta vista de arriba, con el área elegida. Arrastrando se mueve.
fn plano(ui: &mut Ui, m: &Modelo, t: &Tableta, a: &mut Tab, pantalla: &Pantalla, imagen: Option<TextureId>) {
    let e = (360.0 / m.ancho).min(210.0 / m.alto);
    let (r, resp) = ui.allocate_exact_size(vec2(m.ancho, m.alto) * e, Sense::drag());
    let p = ui.painter();
    p.rect(r, 6, tema().fondo, Stroke::new(1.0, tema().borde), StrokeKind::Inside);
    let caja = |[x, y, w, h]: [f32; 4]| Rect::from_center_size(r.min + vec2(x, y) * e, vec2(w, h) * e).intersect(r);
    if a.modo != Modo::Relativo {
        if a.proporcion && !m.con_pantalla() {
            p.rect_stroke(caja(a.area(m)), 3, Stroke::new(1.0, tema().borde), StrokeKind::Inside);
        }
        let util = caja(a.area_util(m, pantalla));
        if let Some(i) = imagen {
            // Girada igual que la tableta: cada punto muestra adónde va el lápiz.
            let mut malla = Mesh::with_texture(i);
            for (pos, (u, v)) in [util.left_top(), util.right_top(), util.right_bottom(), util.left_bottom()].into_iter().zip(a.esquinas()) {
                malla.vertices.push(epaint::Vertex { pos, uv: pos2(u, v), color: Color32::from_gray(205) });
            }
            malla.indices = vec![0, 1, 2, 0, 2, 3];
            p.add(malla);
            p.rect_stroke(util, 0, Stroke::new(1.5, tema().pluma), StrokeKind::Outside);
        } else {
            p.rect(util, 3, tema().elegido.gamma_multiply(0.35), Stroke::new(1.5, tema().pluma), StrokeKind::Inside);
            p.text(util.center(), Align2::CENTER_CENTER, "Área que usa la pantalla", FontId::proportional(11.0), tema().suave);
        }
        if resp.dragged() && a.area.is_some() {
            let [x, y, w, h] = a.area(m);
            let d = resp.drag_delta() / e;
            a.area = Some([x + d.x, y + d.y, w, h]);
        }
        if a.area.is_some() {
            resp.on_hover_cursor(CursorIcon::Grab).on_hover_text("Arrastra para mover el área");
        }
    }
    if let Some(l) = t.lapiz {
        let (x, y) = m.lugar(&l);
        let c = r.min + vec2(x, y) * e;
        let k = l.presion as f32 / m.presion as f32;
        // La línea muestra para dónde se inclina.
        let d = vec2(l.inclinacion.0 as f32, l.inclinacion.1 as f32) * 0.7;
        p.line_segment([c, c + d], Stroke::new(3.0, tema().texto));
        p.circle(c, 4.0 + k * 10.0, tema().flecha.gamma_multiply(0.75), Stroke::new(1.5, tema().texto));
    }
}

/// Curva de presión: los puntos se arrastran y se ve en vivo cuánto se aprieta y cuánto llega.
fn presion(ui: &mut Ui, m: &Modelo, t: &Tableta, a: &mut Tab) {
    ui.label("Presión");
    ui.horizontal(|ui| {
        for (n, ayuda, c) in tabletas::CURVAS {
            if ui.selectable_label(a.curva == c, n).on_hover_text(ayuda).clicked() {
                a.curva = c;
            }
        }
    });
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(300.0, 210.0), Sense::hover());
        let r = r.shrink(8.0);
        let en = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.bottom() - y * r.height());
        let mut c = a.curva;
        tabletas::ordenar(&mut c);
        let mut tocado = None;
        for i in 0..4 {
            let resp = ui.interact(Rect::from_center_size(en(c[i][0], c[i][1]), Vec2::splat(24.0)), ui.scope_id().with(("curva", i)), Sense::drag()).on_hover_cursor(CursorIcon::Grab);
            if resp.hovered() || resp.dragged() {
                tocado = Some(i);
            }
            if resp.dragged()
                && let Some(p) = resp.interact_pointer_pos()
            {
                // Un punto no empuja a los otros.
                let (abajo, arriba) = (if i > 0 { c[i - 1] } else { [-0.02, 0.0] }, if i < 3 { c[i + 1] } else { [1.02, 1.0] });
                let (x, y) = ((p.x - r.left()) / r.width(), (r.bottom() - p.y) / r.height());
                c[i] = [x.clamp(abajo[0] + 0.02, (arriba[0] - 0.02).max(abajo[0] + 0.02)), y.clamp(abajo[1], arriba[1])];
                tabletas::ordenar(&mut c);
                a.curva = c;
            }
        }
        let p = ui.painter();
        p.rect(r, 4, tema().fondo, Stroke::new(1.0, tema().borde), StrokeKind::Outside);
        for k in 1..4 {
            let k = k as f32 / 4.0;
            p.line_segment([en(k, 0.0), en(k, 1.0)], Stroke::new(1.0, tema().borde.gamma_multiply(0.5)));
            p.line_segment([en(0.0, k), en(1.0, k)], Stroke::new(1.0, tema().borde.gamma_multiply(0.5)));
        }
        let linea = (0..=80).map(|k| k as f32 / 80.0).filter(|x| *x >= c[0][0]).map(|x| en(x, tabletas::seguir(&c, x)));
        p.add(Shape::line(std::iter::once(en(c[0][0], 0.0)).chain([en(c[0][0], c[0][1])]).chain(linea).collect(), Stroke::new(2.5, tema().pluma)));
        for (i, q) in c.iter().enumerate() {
            p.circle(en(q[0], q[1]), if tocado == Some(i) { 8.0 } else { 6.0 }, tema().panel, Stroke::new(2.0, tema().flecha));
        }
        let ahora = t.lapiz.filter(|l| l.presion > 0).map(|l| (l.presion as f32 / m.presion as f32, a.fuerza(l.presion, m.presion).unwrap_or(0.0)));
        if let Some((x, y)) = ahora {
            p.line_segment([en(x, 0.0), en(x, y)], Stroke::new(1.0, tema().bien));
            p.circle_filled(en(x, y), 5.0, tema().bien);
        }
        ui.add_space(12.0);
        ui.vertical(|ui| {
            for (n, v) in [("Aprietas", ahora.map(|x| x.0)), ("Llega al programa", ahora.map(|x| x.1))] {
                ui.horizontal(|ui| {
                    suave(ui, n);
                    ui.label(v.map_or("—".into(), |v| format!("{:.0} %", v * 100.0)));
                });
            }
            ui.add_space(6.0);
            for (i, eje, n) in [(0, 0, "Toca desde"), (3, 0, "Máximo al apretar"), (0, 1, "Grosor mínimo"), (3, 1, "Grosor máximo")] {
                ui.horizontal(|ui| {
                    let mut v = c[i][eje] * 100.0;
                    let (desde, hasta) = if i == 0 { (0.0, c[1][eje] * 100.0 - if eje == 0 { 2.0 } else { 0.0 }) } else { (c[2][eje] * 100.0 + if eje == 0 { 2.0 } else { 0.0 }, 100.0) };
                    if ui.add(DragValue::new(&mut v).range(desde..=hasta.max(desde)).speed(0.3).fixed_decimals(0).suffix(" %")).changed() {
                        c[i][eje] = v / 100.0;
                        tabletas::ordenar(&mut c);
                        a.curva = c;
                    }
                    ui.label(n);
                });
            }
            ui.add_space(6.0);
            suave(ui, "Arrastra los puntos. De izquierda a derecha, cuánto aprietas; de abajo arriba, cuánto llega.");
        });
    });
}

/// Atajos comunes en los programas de dibujo. Quedan apretados mientras se aprieta la tecla.
const DIBUJO: [(&str, &[u16]); 12] = [
    ("Pincel (B)", &[b'B' as u16]),
    ("Borrador (E)", &[b'E' as u16]),
    ("Mover el lienzo (Espacio)", &[0x20]),
    ("Cuentagotas (Alt)", &[0x12]),
    ("Línea recta (Mayús)", &[0x10]),
    ("Selección múltiple (Ctrl)", &[0x11]),
    ("Girar el lienzo (R)", &[b'R' as u16]),
    ("Lazo (L)", &[b'L' as u16]),
    ("Deseleccionar", &[0x11, b'D' as u16]),
    ("Transformar", &[0x11, b'T' as u16]),
    ("Seleccionar todo", &[0x11, b'A' as u16]),
    ("Rehacer (Ctrl + Mayús + Z)", &[0x11, 0x10, b'Z' as u16]),
];

/// Para empezar: deshacer, rehacer, pincel, borrador, mover, acercar, alejar y guardar.
fn de_dibujo(k: u8) -> Accion {
    let t: &[u16] = match k {
        0 => &[0x11, b'Z' as u16],
        1 => &[0x11, b'Y' as u16],
        2 => &[b'B' as u16],
        3 => &[b'E' as u16],
        4 => &[0x20],
        5 => &[0x11, 0xBB],
        6 => &[0x11, 0xBD],
        7 => &[0x11, b'S' as u16],
        _ => return Accion::Nada,
    };
    Accion::Teclas(t.to_vec())
}

fn nombrar(a: &Accion) -> String {
    match a {
        Accion::Teclas(t) => DIBUJO.iter().find(|d| d.1 == t.as_slice()).map_or_else(|| a.nombre(), |d| d.0.into()),
        _ => a.nombre(),
    }
}

/// Dónde se elige Windows Ink en cada programa.
const PROGRAMAS: [(&str, &str); 4] = [
    ("Clip Studio Paint:", "Archivo > Preferencias > Tableta, y elige «Tablet PC» en vez de «WinTab»."),
    ("Krita:", "Preferencias > Configurar Krita > Ajustes de la tableta, y elige «Windows 8+ Pointer Input»."),
    ("Photoshop:", "usa Windows Ink si no se lo cambió. Revisa que «Usar WinTab» no esté marcado en Preferencias > Herramientas, y si alguien creó un archivo PSUserConfig.txt para usar WinTab, quítalo."),
    ("Otros:", "busca «Windows Ink», «Tablet PC» o «Pointer» en sus ajustes de tableta o lápiz. Si solo admite WinTab, usa el controlador de la marca y desmarca «Manejarla con esta app»."),
];

/// Por qué la hoja no recibió presión, según lo que se sabe de la tableta.
fn sin_presion(l: &[Tableta], ajustes: &std::collections::BTreeMap<String, Tab>) -> &'static str {
    let Some(t) = l.iter().find(|t| t.manejada).or(l.iter().find(|t| t.modelo.is_some())).or(l.first()) else {
        return "No llega presión: Windows no ve ninguna tableta, esto parece un mouse.";
    };
    if t.modelo.is_none() {
        return "No llega presión. Activa «Windows Ink» en el programa de su marca.";
    }
    if !t.manejada {
        return "No llega presión. Marca arriba «Manejarla con esta app», o activa «Windows Ink» en el programa de su marca.";
    }
    if ajustes.get(&t.nombre).is_some_and(|a| a.modo != Modo::Lapiz) {
        return "No llega presión: en «Cómo se comporta» elige «Lápiz». Los otros dos modos no la usan.";
    }
    if t.muestra.mayor == 0 {
        return "La tableta no manda la presión. Cierra el programa de su marca, reconéctala y, si sigue, copia el diagnóstico.";
    }
    "La tableta manda la presión, pero no llega a Windows. Puede haber otro programa manejándola: ciérralo o copia el diagnóstico."
}

/// El área no puede salirse de la tableta.
fn acomodar(a: &mut Tab, m: &Modelo) {
    if let Some([x, y, w, h]) = &mut a.area {
        *w = w.clamp(5.0, m.ancho);
        *h = h.clamp(5.0, m.alto);
        *x = x.clamp(*w / 2.0, m.ancho - *w / 2.0);
        *y = y.clamp(*h / 2.0, m.alto - *h / 2.0);
    }
}

impl App {
    pub(super) fn dejar_tabletas(&mut self) {
        self.tab.grabando = None;
        self.tab.trazos.clear();
        self.tab.presion = None;
        // Al volver se mira de nuevo qué hay instalado.
        self.tab.programas = None;
        // La imagen de la pantalla no se guarda.
        self.tab.imagen = None;
        self.tab.llega = Default::default();
    }

    pub(super) fn tabletas(&mut self, ui: &mut Ui) {
        let (lista, buscado) = {
            let v = self.tabletas.vista.lock().unwrap();
            (v.lista.clone(), v.buscado)
        };
        if self.tab.programas.is_none() {
            self.tab.programas = Some(tabletas::programas());
        }
        // Una tableta con pantalla puede conectarse con la página abierta.
        if self.tab.miradas.is_none_or(|t| t.elapsed().as_secs() >= 2) {
            self.tab.miradas = Some(std::time::Instant::now());
            self.tab.pantallas = tabletas::pantallas();
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Tabletas gráficas").size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| suave(ui, "Sin probar con aparatos reales"));
        });
        ui.add_space(8.0);
        let mut zona = ScrollArea::vertical().auto_shrink(false);
        // Para las capturas de desarrollo.
        if cfg!(debug_assertions) && let Some(y) = std::env::var("LUCKY_BAJAR").ok().and_then(|v| v.parse().ok()) {
            zona = zona.vertical_scroll_offset(y);
        }
        zona.show(ui, |ui| {
            for t in &lista {
                ui.push_id(&t.nombre, |ui| self.tableta(ui, t));
            }
            if lista.is_empty() {
                suave(ui, if buscado { "No hay ninguna tableta conectada. Conecta una por USB y aparece sola." } else { "Buscando…" });
                ui.add_space(8.0);
            }
            self.hoja(ui, &lista);
            self.controladores(ui, &lista);
            self.catalogo(ui);
            let t = RichText::new("Modelos y formatos: datos de OpenTabletDriver (LGPL-3.0)").size(9.0).color(tema().suave.gamma_multiply(0.7));
            ui.add(Hyperlink::from_label_and_url(t, "https://opentabletdriver.net"));
        });
    }

    fn tableta(&mut self, ui: &mut Ui, t: &Tableta) {
        let mut a = self.cfg.tabletas.get(&t.nombre).cloned().unwrap_or_default();
        let antes = a.clone();
        if self.simulado && t.manejada {
            a.maneja = true;
        }
        tarjeta(ui, &t.nombre, |ui| {
            let Some(m) = t.modelo else {
                suave(ui, "Conectada, pero no conozco este modelo. Funciona con el programa de su marca: abajo están los enlaces.");
                return;
            };
            suave(ui, &datos(m));
            ui.add_space(4.0);
            ui.checkbox(&mut a.maneja, "Manejarla con esta app").on_hover_text("Reemplaza al programa de la marca mientras esté marcado");
            if !a.maneja {
                suave(ui, "Sin marcar, la app no le manda nada: la maneja Windows o el programa de su marca.");
                return;
            }
            if let Some(e) = &t.error {
                ui.colored_label(tema().mal, e);
            }
            if self.tab.programas.as_ref().is_some_and(|p| !p.is_empty()) {
                ui.colored_label(tema().flecha, "Tienes instalado un programa de tabletas. Ciérralo: si los dos la manejan a la vez, el puntero salta.");
            }
            suave(ui, "Para volver al programa de su marca, desmarca esto, desenchúfala y vuelve a conectarla.");
        });
        if let (Some(m), true) = (t.modelo, a.maneja) {
            self.manejo(ui, t, m, &mut a);
        }
        if a != antes && !self.simulado {
            self.cfg.tabletas.insert(t.nombre.clone(), a);
            self.tabletas.ajustar(&self.cfg.tabletas);
            self.pendiente = true;
        }
    }

    fn manejo(&mut self, ui: &mut Ui, t: &Tableta, m: &'static Modelo, a: &mut Tab) {
        let pantalla = tabletas::elegida(m, a.pantalla.as_deref(), &self.tab.pantallas);
        let imagen = if a.modo == Modo::Relativo { None } else { self.tab.ver(ui.ctx(), &pantalla, self.simulado) };
        tarjeta(ui, "Área y pantalla", |ui| {
            ui.horizontal_top(|ui| {
                plano(ui, m, t, a, &pantalla, imagen);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    let dato = |ui: &mut Ui, n: &str, v: String| {
                        ui.horizontal(|ui| {
                            suave(ui, n);
                            ui.label(v);
                        });
                    };
                    match &t.lapiz {
                        Some(l) => {
                            dato(ui, "Presión", format!("{:.0} %", l.presion as f32 * 100.0 / m.presion as f32));
                            dato(ui, "Inclinación", format!("{}°, {}°", l.inclinacion.0, l.inclinacion.1));
                            if l.borrador {
                                ui.label("Borrador");
                            }
                        }
                        None => suave(ui, "Acerca el lápiz para verlo aquí."),
                    }
                    if m.teclas > 0 {
                        let l: Vec<String> = (0..m.teclas).filter(|k| t.teclas >> k & 1 != 0).map(|k| (k + 1).to_string()).collect();
                        dato(ui, "Teclas apretadas", if l.is_empty() { "ninguna".into() } else { l.join(", ") });
                    }
                });
            });
            ui.add_space(8.0);
            fila(ui, "Cómo se comporta", |ui| {
                for (v, n, ayuda) in [
                    (Modo::Lapiz, "Lápiz", "Con presión e inclinación, para dibujar. Los programas tienen que usar Windows Ink"),
                    (Modo::Mouse, "Puntero", "Lleva el puntero al lugar tocado, sin presión. Sirve para juegos como osu!"),
                    (Modo::Relativo, "Como un mouse", "Mueve el puntero desde donde está"),
                ] {
                    if ui.selectable_label(a.modo == v, n).on_hover_text(ayuda).clicked() {
                        a.modo = v;
                    }
                }
                false
            });
            fila(ui, "Tableta girada", |ui| {
                for g in [0, 90, 180, 270] {
                    if ui.selectable_label(a.giro == g, format!("{g}°")).clicked() {
                        a.giro = g;
                    }
                }
                false
            });
            if a.modo == Modo::Relativo {
                fila(ui, "Velocidad", |ui| ui.add(Slider::new(&mut a.velocidad, 1.0..=50.0).logarithmic(true).fixed_decimals(0)).changed());
                return;
            }
            fila(ui, "Pantalla", |ui| {
                let l = &self.tab.pantallas;
                let nombre = |p: &Pantalla| {
                    let i = l.iter().position(|x| x == p).unwrap_or(0) + 1;
                    format!("Pantalla {i} ({} × {}){}", p.ancho, p.alto, if p.principal { ", principal" } else { "" })
                };
                let suya = tabletas::propia(m, l).map(|i| &l[i]);
                let sola = suya.map_or("La principal".into(), |p| format!("La de la tableta: {}", nombre(p).to_lowercase()));
                let actual = match a.pantalla.as_deref() {
                    None => sola.clone(),
                    Some("*") => "Todas juntas".into(),
                    Some(n) => l.iter().find(|p| p.nombre == n).map_or(format!("Desconectada. {sola}"), nombre),
                };
                ComboBox::from_id_salt("pantalla").width(380.0).selected_text(actual).show_ui(ui, |ui| {
                    ui.selectable_value(&mut a.pantalla, None, sola);
                    for p in l {
                        ui.selectable_value(&mut a.pantalla, Some(p.nombre.clone()), nombre(p));
                    }
                    if l.len() > 1 {
                        ui.selectable_value(&mut a.pantalla, Some("*".into()), "Todas juntas");
                    }
                });
                false
            });
            if m.con_pantalla() {
                if self.tab.pantallas.len() < 2 {
                    suave(ui, "Esta tableta también es una pantalla, y Windows ve una sola. Si no la estás duplicando, revisa el cable de video y elige «Extender» con Windows + P.");
                } else if a.pantalla.is_none() && tabletas::propia(m, &self.tab.pantallas).is_none() {
                    ui.colored_label(tema().flecha, "No pude saber cuál es la pantalla de la tableta: elígela arriba.");
                }
                for (i, n, ayuda) in [(0, "Correr el puntero a lo ancho", "Si sale a la izquierda de la punta, súbelo"), (1, "Correr el puntero a lo alto", "Si sale arriba de la punta, súbelo")] {
                    fila(ui, n, |ui| ui.add(Slider::new(&mut a.corregir[i], -8.0..=8.0).step_by(0.1).fixed_decimals(1).suffix(" mm")).on_hover_text(ayuda).changed());
                }
            } else {
                ui.checkbox(&mut a.proporcion, "Mantener la proporción").on_hover_text("Recorta el área para que un círculo salga redondo");
            }
            let mut entera = a.area.is_none();
            if ui.checkbox(&mut entera, "Usar toda la tableta").changed() {
                a.area = (!entera).then_some([m.ancho / 2.0, m.alto / 2.0, m.ancho * 0.6, m.alto * 0.6]);
            }
            if let Some([_, _, w, h]) = &mut a.area {
                fila(ui, "Tamaño del área", |ui| {
                    ui.add(DragValue::new(w).range(5.0..=m.ancho).speed(0.3).fixed_decimals(0).suffix(" mm"));
                    ui.label("×");
                    ui.add(DragValue::new(h).range(5.0..=m.alto).speed(0.3).fixed_decimals(0).suffix(" mm"));
                    false
                });
            }
            acomodar(a, m);
        });
        tarjeta(ui, "Lápiz", |ui| {
            if a.modo == Modo::Lapiz {
                presion(ui, m, t, a);
                ui.add_space(6.0);
            } else {
                let mut desde = a.curva[0][0] * 100.0;
                fila(ui, "Toca desde", |ui| ui.add(Slider::new(&mut desde, 0.0..=50.0).fixed_decimals(0).suffix(" % de presión")).changed());
                if desde != a.curva[0][0] * 100.0 {
                    a.curva[0][0] = desde / 100.0;
                    tabletas::ordenar(&mut a.curva);
                }
            }
            if a.modo != Modo::Relativo {
                fila(ui, "Suavizado", |ui| ui.add(Slider::new(&mut a.suavizado, 0..=100).suffix(" %")).on_hover_text("Líneas más parejas, con un poco de retraso").changed());
            }
            for b in 0..m.botones {
                let n = if m.botones == 1 { "Botón".into() } else { format!("Botón {}", b + 1) };
                let v = a.botones.get(&b).cloned().unwrap_or_else(|| Tab::de_fabrica(b));
                if let Some(x) = self.accion(ui, &n, Que::Boton(b), &v, &Tab::de_fabrica(b)) {
                    a.botones.insert(b, x);
                }
            }
        });
        if m.teclas > 0 || !m.ruedas.is_empty() {
            tarjeta(ui, "Teclas y rueda de la tableta", |ui| {
                if m.teclas > 0 {
                    ui.horizontal(|ui| {
                        if ui.button("Poner atajos de dibujo").on_hover_text("Deshacer, rehacer, pincel, borrador, mover el lienzo, acercar, alejar y guardar. Reemplaza lo que haya").clicked() {
                            a.teclas = (0..m.teclas).map(|k| (k, de_dibujo(k))).filter(|x| x.1 != Accion::Nada).collect();
                        }
                        if ui.add_enabled(a.teclas.values().any(|x| *x != Accion::Nada), Button::new("Quitar todos")).clicked() {
                            a.teclas.clear();
                        }
                    });
                    ui.add_space(4.0);
                }
                for k in 0..m.teclas {
                    let v = a.teclas.get(&k).cloned().unwrap_or(Accion::Nada);
                    if let Some(x) = self.accion(ui, &format!("Tecla {}", k + 1), Que::Tecla(k), &v, &Accion::Nada) {
                        a.teclas.insert(k, x);
                    }
                }
                for r in 0..m.ruedas.len() as u8 {
                    let n = if m.ruedas.len() == 1 { "Rueda".into() } else { format!("Rueda {}", r + 1) };
                    let v = a.ruedas.get(&r).cloned().unwrap_or([Accion::Nada, Accion::Nada]);
                    for (lado, cual) in ["hacia un lado", "hacia el otro"].into_iter().enumerate() {
                        if let Some(x) = self.accion(ui, &format!("{n}, {cual}"), Que::Rueda(r, lado), &v[lado], &Accion::Nada) {
                            a.ruedas.entry(r).or_insert([Accion::Nada, Accion::Nada])[lado] = x;
                        }
                    }
                }
                suave(ui, "La numeración puede no seguir el orden de la tableta: aprieta una y arriba se ve cuál es.");
            });
        }
    }

    /// Renglón para elegir qué hace un botón. `normal` es lo que vuelve con «Restablecer».
    fn accion(&mut self, ui: &mut Ui, nombre: &str, que: Que, actual: &Accion, normal: &Accion) -> Option<Accion> {
        let (mut r, mut elegido) = (None, None);
        if self.tab.grabando == Some(que) {
            match ui.input(combinacion) {
                Some(Some(t)) => {
                    self.tab.grabando = None;
                    return Some(Accion::Teclas(t));
                }
                Some(None) => self.tab.grabando = None,
                None => {}
            }
        }
        fila(ui, nombre, |ui| {
            if self.tab.grabando == Some(que) {
                ui.colored_label(tema().pluma, "Aprieta la combinación (Esc cancela)");
                if ui.button("Cancelar").clicked() {
                    self.tab.grabando = None;
                }
                return false;
            }
            ComboBox::from_id_salt(format!("{que:?}")).width(220.0).height(420.0).truncate().selected_text(nombrar(actual)).show_ui(ui, |ui| {
                let mut op = |ui: &mut Ui, x: Accion| {
                    if ui.selectable_label(*actual == x, x.nombre()).clicked() {
                        r = Some(x);
                    }
                };
                op(ui, Accion::Nada);
                if matches!(que, Que::Boton(_)) {
                    op(ui, Accion::Borrador);
                }
                suave(ui, "Programas de dibujo");
                for (n, t) in DIBUJO {
                    let x = Accion::Teclas(t.to_vec());
                    if ui.selectable_label(*actual == x, n).clicked() {
                        elegido = Some(x);
                    }
                }
                if !self.cfg.teclado.macros.is_empty() {
                    suave(ui, "Macros");
                    for m in &self.cfg.teclado.macros {
                        op(ui, Accion::Macro(m.nombre.clone()));
                    }
                }
                suave(ui, "Mouse");
                for n in [2, 3, 1, 4, 5] {
                    op(ui, Accion::Clic(n));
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
            if ui.button("Grabar teclas").on_hover_text("Usa cualquier tecla o combinación, por ejemplo la del pincel o el borrador").clicked() {
                self.tab.grabando = Some(que);
            }
            if ui.button("Programa…").clicked()
                && let Some(p) = rfd::FileDialog::new().set_title("Programa o archivo para abrir").pick_file()
            {
                r = Some(Accion::Abrir(p));
            }
            if actual != normal && ui.button("Restablecer").clicked() {
                r = Some(normal.clone());
            }
            false
        });
        r.or(elegido)
    }

    fn diagnostico(&self, lista: &[Tableta]) -> String {
        let mut t = format!("LuckyHub {VERSION}, diagnóstico de tabletas\n");
        for x in lista {
            t += &format!("\n{}\n  partes: {}\n", x.nombre, x.partes);
            let a = self.cfg.tabletas.get(&x.nombre).cloned().unwrap_or_default();
            t += &format!("  manejada: {} · marcada: {} · modo: {:?} · error: {}\n", x.manejada, a.maneja, a.modo, x.error.as_deref().unwrap_or("no"));
            t += &format!("  curva: {:?} · giro: {} · corregir: {:?} · área: {:?}\n", a.curva, a.giro, a.corregir, a.area);
            if let Some(m) = x.modelo {
                t += &format!("  mayor presión recibida: {} de {} · pantalla propia: {}\n", x.muestra.mayor, m.presion, tabletas::propia(m, &self.tab.pantallas).map_or("no".into(), |i| (i + 1).to_string()));
            }
            for (n, e) in x.muestra.tipos.values() {
                t += &format!("  {n} × {e}\n");
            }
        }
        t += &format!("\nhoja de prueba: {} trazos, presión máxima {:.0} %\n", self.tab.trazos.len(), self.tab.mayor * 100.0);
        for (i, p) in self.tab.pantallas.iter().enumerate() {
            t += &format!("pantalla {}: {} × {}, {} × {} mm{}\n", i + 1, p.ancho, p.alto, p.mm.0, p.mm.1, if p.principal { ", principal" } else { "" });
        }
        let l: Vec<&str> = self.tab.programas.iter().flatten().map(|p| p.0.as_str()).collect();
        t + &format!("programas de tabletas: {} · WinTab: {}\n", if l.is_empty() { "ninguno".into() } else { l.join(", ") }, if tabletas::hay_wintab() { "sí" } else { "no" })
    }

    /// Hoja para probar la presión, con cualquier tableta y cualquier controlador.
    fn hoja(&mut self, ui: &mut Ui, lista: &[Tableta]) {
        tarjeta(ui, "Probar el lápiz", |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 190.0), Sense::drag());
            let mut tocado = false;
            for e in ui.input(|i| i.events.clone()) {
                let Event::Touch { pos, phase, force, .. } = e else { continue };
                tocado = true;
                self.tab.toque = Some(std::time::Instant::now());
                if phase == TouchPhase::Start && r.contains(pos) {
                    self.tab.apoyado = true;
                    self.tab.trazos.push(Vec::new());
                }
                if matches!(phase, TouchPhase::End | TouchPhase::Cancel) {
                    self.tab.apoyado = false;
                }
                if self.tab.apoyado && r.contains(pos) {
                    self.tab.presion = force;
                    self.tab.mayor = self.tab.mayor.max(force.unwrap_or(0.0));
                    if let Some(t) = self.tab.trazos.last_mut() {
                        t.push((pos - r.min, force.unwrap_or(0.4)));
                    }
                }
            }
            // Sin toques, vale el puntero: así llega una tableta en modo mouse. El lápiz también mueve el
            // puntero un instante después: eso no es otro trazo.
            tocado |= self.tab.toque.is_some_and(|t| t.elapsed().as_millis() < 700);
            if !tocado && let Some(p) = resp.interact_pointer_pos() {
                if resp.drag_started() {
                    self.tab.presion = None;
                    self.tab.trazos.push(Vec::new());
                }
                if resp.dragged() && let Some(t) = self.tab.trazos.last_mut() && t.last().is_none_or(|u| u.0 != p - r.min) && r.contains(p) && self.tab.presion.is_none() {
                    t.push((p - r.min, 0.4));
                }
            }
            // Los trazos viejos se van solos.
            while self.tab.trazos.iter().map(Vec::len).sum::<usize>() > 6000 {
                self.tab.trazos.remove(0);
            }
            let p = ui.painter().with_clip_rect(r);
            p.rect(r, 6, tema().fondo, Stroke::new(1.0, tema().borde), StrokeKind::Inside);
            if self.tab.trazos.is_empty() {
                p.text(r.center(), Align2::CENTER_CENTER, "Dibuja aquí: el trazo engorda con la presión", FontId::proportional(14.0), tema().suave);
            }
            for t in &self.tab.trazos {
                for l in t.windows(2) {
                    p.line_segment([r.min + l[0].0, r.min + l[1].0], Stroke::new(1.0 + l[1].1 * 13.0, tema().pluma));
                }
                for (q, f) in t {
                    p.circle_filled(r.min + *q, 0.5 + f * 6.5, tema().pluma);
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.tab.trazos.is_empty(), Button::new("Limpiar")).clicked() {
                    self.tab.trazos.clear();
                    (self.tab.presion, self.tab.mayor) = (None, 0.0);
                }
                match self.tab.trazos.is_empty() {
                    false if self.tab.mayor > 0.0 => {
                        ui.colored_label(tema().bien, format!("La presión llega a Windows. Máxima: {:.0} %", self.tab.mayor * 100.0));
                    }
                    false => {
                        ui.colored_label(tema().flecha, sin_presion(lista, &self.cfg.tabletas));
                    }
                    true => {}
                }
            });
            ui.add_space(6.0);
            CollapsingHeader::new("Aquí hay presión, pero en mi programa de dibujo no").show(ui, |ui| {
                suave(ui, "El programa tiene que tomar el lápiz de Windows (Windows Ink) y no de WinTab. Después de cambiarlo, ciérralo y ábrelo de nuevo:");
                for (n, t) in PROGRAMAS {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(n).strong());
                        suave(ui, t);
                    });
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button("Copiar diagnóstico").on_hover_text("Modelo, ajustes y ejemplos de lo que manda la tableta, para pegarlos en un mensaje. No incluye nada personal").clicked() {
                    ui.ctx().copy_text(self.diagnostico(lista));
                    self.tab.copiado = Some(std::time::Instant::now());
                }
                if self.tab.copiado.is_some_and(|t| t.elapsed().as_secs() < 4) {
                    suave(ui, "Copiado. Dibuja un poco antes de copiarlo, para que tenga datos.");
                }
            });
        });
    }

    fn controladores(&mut self, ui: &mut Ui, conectadas: &[Tableta]) {
        tarjeta(ui, "Programas y controladores", |ui| {
            for (n, p) in self.tab.programas.iter().flatten() {
                fila(ui, n, |ui| {
                    if ui.button("Abrir").clicked()
                        && let Err(e) = crate::acciones::abrir(p)
                    {
                        self.aviso = Some(e);
                    }
                    false
                });
            }
            suave(ui, "Página oficial de cada marca, para bajar su controlador:");
            ui.horizontal_wrapped(|ui| {
                for (m, u) in DESCARGAS {
                    let suya = conectadas.iter().any(|t| t.marca == *m);
                    let t = RichText::new(*m).color(tema().pluma);
                    ui.add(Hyperlink::from_label_and_url(if suya { t.strong().underline() } else { t }, *u)).on_hover_text(*u);
                }
            });
        });
    }

    /// Lista de modelos, para saber si uno sirve antes de conectarlo.
    fn catalogo(&mut self, ui: &mut Ui) {
        let todos = tabletas::modelos();
        tarjeta(ui, "¿Está mi modelo?", |ui| {
            ui.add(TextEdit::singleline(&mut self.tab.buscar).hint_text("Por ejemplo: Huion H610, CTL-472, Deco").desired_width(320.0));
            let b = self.tab.buscar.trim().to_lowercase();
            if b.is_empty() {
                let mut marcas: std::collections::BTreeMap<&str, usize> = Default::default();
                for m in todos {
                    *marcas.entry(&m.marca).or_default() += 1;
                }
                let mut l: Vec<_> = marcas.into_iter().collect();
                l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
                let l: Vec<String> = l.into_iter().map(|(m, n)| format!("{m} ({n})")).collect();
                suave(ui, &format!("{} modelos: {}.", todos.len(), l.join(", ")));
                return;
            }
            let l: Vec<&Modelo> = todos.iter().filter(|m| b.split_whitespace().all(|p| m.nombre.to_lowercase().contains(p))).collect();
            if l.is_empty() {
                suave(ui, "No está en la lista. Igual puede funcionar con el programa de su marca.");
            }
            for m in l.iter().take(12) {
                ui.label(&m.nombre);
                suave(ui, &datos(m));
            }
            if l.len() > 12 {
                suave(ui, &format!("Y {} más: escribe algo más del nombre.", l.len() - 12));
            }
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn atajos_de_dibujo() {
        let l: Vec<Accion> = (0..9).map(de_dibujo).collect();
        assert_eq!(l.iter().map(nombrar).collect::<Vec<_>>()[..5], ["Deshacer", "Rehacer", "Pincel (B)", "Borrador (E)", "Mover el lienzo (Espacio)"]);
        assert!(l[8] == Accion::Nada && l[..8].iter().all(|a| l.iter().filter(|b| *b == a).count() == 1));
    }

    #[test]
    fn el_area_no_se_sale() {
        let m = tabletas::modelos().iter().find(|m| m.nombre == "Wacom CTL-472").unwrap();
        let mut a = Tab { area: Some([-50.0, 900.0, 500.0, 20.0]), ..Default::default() };
        acomodar(&mut a, m);
        let [x, y, w, h] = a.area.unwrap();
        assert!(x - w / 2.0 >= -0.01 && x + w / 2.0 <= m.ancho + 0.01 && y + h / 2.0 <= m.alto + 0.01);
        assert!(datos(m).contains("2048 niveles de presión · 2 botones"), "{}", datos(m));
    }
}
