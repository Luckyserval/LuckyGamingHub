//! Animación al abrir: un trébol se abre hoja por hoja, da una vuelta y descubre el nombre.
//!
//! La hoja la dibuja `assets/hacer-hoja.py`; las letras, `assets/hacer-serval.py`.

use crate::tema::textura;
use eframe::egui::*;

/// Cada cuánto brota una hoja y lo que tarda en abrirse, en segundos.
const TURNO: f32 = 0.13;
const HOJA: f32 = 0.32;
/// Comienzo y duración de la vuelta y de la salida del nombre.
const VUELTA: (f32, f32) = (0.55, 1.0);
const DESCUBRE: (f32, f32) = (0.85, 0.65);
/// Comienzo y duración de la despedida, tras una pausa con todo a la vista.
const FIN: f32 = 2.3;
const SALIDA: f32 = 0.35;

/// Ancho del nombre: entra completo en la ventana más chica, que mide 720.
const NOMBRE: f32 = 440.0;
/// Medida de la hoja, que nace en el medio de su borde de abajo.
const TAMANO: Vec2 = vec2(94.0, 88.4);

const FONDO: Color32 = Color32::from_rgb(0x15, 0x1E, 0x14);

pub struct Entrada {
    hoja: TextureHandle,
    letras: TextureHandle,
    inicio: Option<f64>,
    /// Momento detenido, para revisar un cuadro.
    fijo: Option<f32>,
}

/// Avance de 0 a 1 de un tramo que empieza y dura eso.
fn tramo(t: f32, (desde, dura): (f32, f32)) -> f32 {
    ((t - desde) / dura).clamp(0.0, 1.0)
}

fn suave(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Crece un poco de más y se asienta.
fn brote(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * t * t * t + 1.4 * t * t
}

impl Entrada {
    pub fn nueva(ctx: &Context, fijo: Option<f32>) -> Self {
        Self {
            hoja: textura(ctx, "hoja", include_bytes!("../assets/lucky/hoja.png")),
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
        let saltar = self.fijo.is_none() && ctx.input(|i| i.pointer.any_pressed() || i.events.iter().any(|e| matches!(e, Event::Key { pressed: true, .. })));
        if t >= FIN + SALIDA || saltar {
            return false;
        }
        ctx.request_repaint();
        Area::new(Id::unique("entrada")).order(Order::Tooltip).fixed_pos(caja.min).movable(false).show(ctx, |ui| {
            // Lo de abajo no recibe clics mientras dura.
            ui.allocate_rect(caja, Sense::click_and_drag());
            let mut p = ui.painter().with_clip_rect(caja);
            p.multiply_opacity(1.0 - suave((t - FIN) / SALIDA));
            self.dibujar(&p, caja, e, t);
        });
        true
    }

    fn dibujar(&self, p: &Painter, caja: Rect, e: f32, t: f32) {
        p.rect_filled(caja, 0, FONDO);
        // El nombre se descubre desde el medio hacia los lados.
        let medida = self.letras.resolution_vec2();
        let r = Rect::from_center_size(caja.center() + vec2(0.0, 100.0) * e, vec2(NOMBRE, NOMBRE * medida.y / medida.x) * e);
        let k = 1.0 - (1.0 - tramo(t, DESCUBRE)).powi(2);
        let visto = Rect::from_center_size(r.center(), vec2(r.width() * k, r.height()));
        let todo = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        p.with_clip_rect(caja.intersect(visto)).image(self.letras.id(), r, todo, Color32::WHITE);

        let centro = caja.center() - vec2(0.0, 55.0) * e;
        let giro = -20.0 + 380.0 * suave(tramo(t, VUELTA));
        for i in 0..4 {
            let m = TAMANO * e * brote(tramo(t, (i as f32 * TURNO, HOJA)));
            let mut hoja = Mesh::with_texture(self.hoja.id());
            hoja.add_rect_with_uv(Rect::from_min_size(centro - vec2(m.x / 2.0, m.y), m), todo, Color32::WHITE);
            hoja.rotate(emath::Rot2::from_angle((45.0 + 90.0 * i as f32 + giro).to_radians()), centro);
            p.add(hoja);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn termina_antes_de_la_salida() {
        for (desde, dura) in [(3.0 * TURNO, HOJA), VUELTA, DESCUBRE] {
            assert!(desde + dura < FIN);
            assert_eq!((tramo(desde, (desde, dura)), tramo(FIN, (desde, dura))), (0.0, 1.0));
        }
        assert!(brote(0.0).abs() < 1e-6 && (brote(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn dibujos_dentro_del_limite() {
        for png in [&include_bytes!("../assets/lucky/hoja.png")[..], include_bytes!("../assets/serval/letras.png")] {
            // Las placas de video aceptan texturas de hasta 2048.
            assert!(eframe::icon_data::from_png_bytes(png).unwrap().width <= 2048);
        }
    }
}
