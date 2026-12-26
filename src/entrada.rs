//! Animación al abrir: el serval cruza el centro caminando y las letras salen del suelo a su paso.
//!
//! Los cuadros los dibuja `assets/hacer-serval.py`: 48 pasos de una caminata felina.

use crate::tema::textura;
use eframe::egui::*;

/// Cuadros de la caminata, en dos hojas de cuatro por fila.
const PASOS: usize = 48;
/// Lo que avanza en un ciclo: con esto las patas no resbalan.
const ZANCADA: f32 = 165.0;
/// Unidades por segundo.
const PASO: f32 = 225.0;
/// Desde el centro del serval hasta pasar la punta de la cola.
const COLA: f32 = 92.0;
/// Lo que sobresale de su centro hacia cada lado.
const MEDIO: f32 = 130.0;
/// Lo que tarda en salir cada letra, la pausa con el nombre completo y la salida.
const LETRA: f32 = 0.5;
const PAUSA: f32 = 0.7;
const SALIDA: f32 = 0.35;

/// Ancho del nombre: entra completo en la ventana más chica, que mide 720.
const NOMBRE: f32 = 640.0;

const FONDO: Color32 = Color32::from_rgb(0x15, 0x1E, 0x14);
const VERDE: Color32 = Color32::from_rgb(0x9B, 0xE0, 0x3A);

pub struct Entrada {
    camina: [TextureHandle; 2],
    letras: TextureHandle,
    inicio: Option<f64>,
    /// Momento detenido, para revisar un cuadro.
    fijo: Option<f32>,
}

/// Comienzo y final de cada letra, de 0 a 1.
fn renglon() -> Vec<[f32; 2]> {
    let l: Vec<f32> = include_str!("../assets/serval/letras.txt").split_whitespace().map(|n| n.parse::<f32>().expect("medida válida") / 1000.0).collect();
    l.chunks_exact(2).map(|c| [c[0], c[1]]).collect()
}

fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Sube un poco de más y se asienta.
fn brote(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * t * t * t + 1.4 * t * t
}

/// Centro del serval, medido desde el centro de una ventana de ese ancho.
fn lugar(t: f32, ancho: f32) -> f32 {
    -ancho / 2.0 - MEDIO + PASO * t
}

/// Momento en que ya salió por el otro lado.
fn cruza(ancho: f32) -> f32 {
    (ancho + 2.0 * MEDIO) / PASO
}

impl Entrada {
    pub fn nueva(ctx: &Context, fijo: Option<f32>) -> Self {
        Self {
            camina: [textura(ctx, "camina", include_bytes!("../assets/serval/camina.png")), textura(ctx, "camina2", include_bytes!("../assets/serval/camina2.png"))],
            letras: textura(ctx, "letras", include_bytes!("../assets/serval/letras.png")),
            inicio: None,
            fijo,
        }
    }

    /// Dibuja encima de todo. Devuelve `false` cuando terminó o se la saltó.
    pub fn mostrar(&mut self, ctx: &Context) -> bool {
        let ahora = ctx.input(|i| i.time);
        // El primer cuadro puede tardar en salir: el reloj parte recién después.
        let t = self.fijo.unwrap_or_else(|| (ahora - *self.inicio.get_or_insert(ahora)) as f32);
        let caja = ctx.content_rect();
        let e = (caja.width() / 720.0).min(caja.height() / 400.0).max(0.4);
        let fin = cruza(caja.width() / e) + PAUSA;
        let saltar = self.fijo.is_none() && ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, Event::Key { pressed: true, .. })));
        if t >= fin + SALIDA || saltar {
            return false;
        }
        ctx.request_repaint();
        Area::new(Id::unique("entrada")).order(Order::Tooltip).fixed_pos(caja.min).movable(false).show(ctx, |ui| {
            // Lo de abajo no recibe clics mientras dura.
            ui.allocate_rect(caja, Sense::click_and_drag());
            let mut p = ui.painter().with_clip_rect(caja);
            p.multiply_opacity(1.0 - suave((t - fin) / SALIDA));
            self.dibujar(&p, caja, e, t);
        });
        true
    }

    fn dibujar(&self, p: &Painter, caja: Rect, e: f32, t: f32) {
        p.rect_filled(caja, 0, FONDO);
        let ancho = caja.width() / e;
        // El nombre queda en el centro; el serval pisa apenas por debajo.
        let piso = caja.center() + vec2(0.0, 62.0) * e;
        let x = lugar(t, ancho);

        let (largo, letras) = (NOMBRE, renglon());
        let alto = largo * self.letras.resolution_vec2().y / self.letras.resolution_vec2().x;
        let base = piso + vec2(-largo / 2.0, -10.0 - alto) * e;
        // Las letras salen del suelo: nada se ve por debajo de esta línea.
        let suelo = p.with_clip_rect(caja.intersect(Rect::everything_above(piso.y - 4.0 * e)));
        for (i, [a, b]) in letras.into_iter().enumerate() {
            let medio = (a + b) / 2.0 * largo - largo / 2.0;
            // Sale cuando la punta de la cola ya la dejó atrás.
            let nace = (medio + COLA + ancho / 2.0 + MEDIO) / PASO;
            let k = (t - nace) / LETRA;
            if k <= 0.0 {
                continue;
            }
            let baja = (1.0 - brote(k)) * (alto + 6.0);
            let r = Rect::from_min_max(base + vec2(a * largo, baja) * e, base + vec2(b * largo, alto + baja) * e);
            suelo.image(self.letras.id(), r, Rect::from_min_max(pos2(a, 0.0), pos2(b, 1.0)), Color32::WHITE);
            // Hojitas que levanta al brotar.
            let v = (t - nace) / 0.6;
            if v < 1.0 {
                for h in 0..5 {
                    let g = (i * 5 + h) as f32 * 2.4;
                    let c = piso + vec2(medio + g.sin() * (10.0 + 24.0 * v), -8.0 - (24.0 + 10.0 * g.cos()) * (4.0 * v * (1.0 - v))) * e;
                    p.circle_filled(c, (1.4 + 0.5 * (h % 3) as f32) * e * (1.0 - v), VERDE.gamma_multiply(0.9));
                }
            }
        }

        if x < ancho / 2.0 + MEDIO {
            let centro = piso + vec2(x, 0.0) * e;
            for (r, a) in [(1.0, 45), (0.82, 45)] {
                p.add(epaint::EllipseShape::filled(centro + vec2(2.0, -0.5) * e, vec2(74.0, 5.0) * e * r, Color32::from_black_alpha(a)));
            }
            let i = ((x / ZANCADA).rem_euclid(1.0) * PASOS as f32) as usize % PASOS;
            let (hoja, i) = (&self.camina[i / 24], i % 24);
            let celda = vec2(0.25, 1.0 / 6.0);
            let uv = Rect::from_min_size(pos2((i % 4) as f32 * celda.x, (i / 4) as f32 * celda.y), celda);
            // El origen de cada cuadro está 8 a la izquierda del medio y 8 sobre el borde.
            p.image(hoja.id(), Rect::from_min_size(centro + vec2(-142.0, -212.0) * e, vec2(300.0, 220.0) * e), uv, Color32::WHITE);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cruza_y_deja_todas_las_letras() {
        let (largo, letras) = (NOMBRE, renglon());
        assert_eq!(letras.len(), "LuckyGamingHub".len());
        assert!(letras.windows(2).all(|l| l[0][0] < l[0][1] && l[0][1] <= l[1][0]));
        for ancho in [720.0, 1000.0, 1700.0] {
            assert!(largo < ancho - 40.0);
            assert_eq!(lugar(0.0, ancho), -ancho / 2.0 - MEDIO);
            assert!((lugar(cruza(ancho), ancho) - ancho / 2.0 - MEDIO).abs() < 0.01);
            // La última termina de salir antes de que empiece la salida.
            let ultima = (largo / 2.0 + COLA + ancho / 2.0 + MEDIO) / PASO + LETRA;
            assert!(ultima < cruza(ancho) + PAUSA);
        }
        assert!(brote(0.0).abs() < 1e-6 && (brote(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cuadros_dentro_del_limite() {
        for png in [&include_bytes!("../assets/serval/camina.png")[..], include_bytes!("../assets/serval/camina2.png")] {
            let i = eframe::icon_data::from_png_bytes(png).unwrap();
            // Las placas de video aceptan texturas de hasta 2048.
            assert_eq!((i.width, i.height), (1860, 2046));
        }
        let i = eframe::icon_data::from_png_bytes(include_bytes!("../assets/serval/letras.png")).unwrap();
        assert!(i.width <= 2048);
    }
}
