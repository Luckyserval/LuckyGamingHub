//! Nombre de la app y temas: colores y dibujos. El tema se elige en Configuración.

use crate::ui::Pagina;
use eframe::egui::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::core::{PCWSTR, w};

pub const NOMBRE: &str = "LuckyGamingHub";
/// Entrada de inicio con Windows, y las de los nombres anteriores.
pub const REGISTRO: PCWSTR = w!("LuckyGamingHub");
pub const REGISTROS_VIEJOS: [PCWSTR; 2] = [w!("QuiverAstroKiyo"), w!("AstroKiyo")];
/// Aviso del proceso de fondo, y los de los nombres anteriores.
pub const AVISO: PCWSTR = w!(r"Local\LuckyGamingHub-fondo");
pub const AVISOS: [PCWSTR; 3] = [AVISO, w!(r"Local\QuiverAstroKiyo-fondo"), w!(r"Local\AstroKiyo-fondo")];

pub struct Tema {
    pub clave: &'static str,
    pub nombre: &'static str,
    pub fondo: Color32,
    pub panel: Color32,
    pub borde: Color32,
    pub texto: Color32,
    pub suave: Color32,
    /// Acento principal.
    pub pluma: Color32,
    /// Texto sobre los botones principales.
    pub sobre_pluma: Color32,
    pub elegido: Color32,
    /// Segundo acento: puntos del ecualizador y nivel al límite.
    pub flecha: Color32,
    pub bien: Color32,
    pub mal: Color32,
    /// Dibujo del menú, cámara apagada, pareja y paisaje de la ventana.
    dibujos: [&'static [u8]; 4],
    /// Otro personaje para el menú: solo Quiver y Mentita.
    extra: Option<&'static [u8]>,
}

/// El nombre y el ícono son los mismos en todos los temas.
const TITULO: &[u8] = include_bytes!("../assets/lucky/titulo.png");
const ICONO: &[u8] = include_bytes!("../assets/lucky/icono.png");

pub fn icono() -> IconData {
    eframe::icon_data::from_png_bytes(ICONO).expect("ícono válido")
}

macro_rules! dibujos {
    ($d:literal) => {
        [
            include_bytes!(concat!("../assets/", $d, "/menu.png")),
            include_bytes!(concat!("../assets/", $d, "/noche.png")),
            include_bytes!(concat!("../assets/", $d, "/pareja.png")),
            include_bytes!(concat!("../assets/", $d, "/fondo.png")),
        ]
    };
}

const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub static TEMAS: [Tema; 5] = [
    // Sabana al amanecer: pasto dorado y cielo verdoso. El serval con verde queda para la entrada y el ícono.
    Tema {
        clave: "serval",
        nombre: "Servales",
        fondo: c(0x141D1E),
        panel: c(0x202B2A),
        borde: c(0x465752),
        texto: c(0xFBF3E0),
        suave: c(0xBCBEA6),
        pluma: c(0xEEC45C),
        sobre_pluma: c(0x2A1D08),
        elegido: c(0x7A5524),
        flecha: c(0xE98E4E),
        bien: c(0x8EC46C),
        mal: c(0xFF8C74),
        dibujos: dibujos!("serval"),
        extra: None,
    },
    // Bosque en sombra, crema del pelaje, lima de la pluma y cuero del carcaj.
    Tema {
        clave: "quiver",
        nombre: "Quiver y Mentita",
        fondo: c(0x16201A),
        panel: c(0x1F2C24),
        borde: c(0x384C3E),
        texto: c(0xFAECCB),
        suave: c(0xACBAA0),
        pluma: c(0xC5E06C),
        sobre_pluma: c(0x1C2A14),
        elegido: c(0x844E32),
        flecha: c(0xF26234),
        bien: c(0x84BE62),
        mal: c(0xFF8A70),
        dibujos: dibujos!("quiver"),
        extra: Some(include_bytes!("../assets/quiver/mentita.png")),
    },
    // Noche violeta y ojos de gato.
    Tema {
        clave: "gatos",
        nombre: "Gatos negros",
        fondo: c(0x181522),
        panel: c(0x252133),
        borde: c(0x443D5E),
        texto: c(0xEEEAF8),
        suave: c(0xACA4C6),
        pluma: c(0xF6C945),
        sobre_pluma: c(0x261C08),
        elegido: c(0x624AA0),
        flecha: c(0xF08096),
        bien: c(0x7ACC8E),
        mal: c(0xFF8484),
        dibujos: dibujos!("gatos"),
        extra: None,
    },
    // Desierto al anochecer, arena y turquesa.
    Tema {
        clave: "fennecs",
        nombre: "Fennecs",
        fondo: c(0x20181C),
        panel: c(0x30242A),
        borde: c(0x5C4448),
        texto: c(0xFBEEDD),
        suave: c(0xCDB3A3),
        pluma: c(0xF2BE78),
        sobre_pluma: c(0x2E1C0C),
        elegido: c(0x8E4A46),
        flecha: c(0x55C4B8),
        bien: c(0x93C67C),
        mal: c(0xFF8A78),
        dibujos: dibujos!("fennecs"),
        extra: None,
    },
    // Sabana al atardecer.
    Tema {
        clave: "chitas",
        nombre: "Chitas",
        fondo: c(0x1C1912),
        panel: c(0x2B261A),
        borde: c(0x564A2E),
        texto: c(0xFBF2DC),
        suave: c(0xC2B492),
        pluma: c(0xFAB032),
        sobre_pluma: c(0x2A1A04),
        elegido: c(0x8A4A20),
        flecha: c(0xF0663C),
        bien: c(0x9CC25C),
        mal: c(0xFF8C70),
        dibujos: dibujos!("chitas"),
        extra: None,
    },
];

static ACTUAL: AtomicUsize = AtomicUsize::new(0);

/// Tema en uso.
pub fn tema() -> &'static Tema {
    &TEMAS[ACTUAL.load(Ordering::Relaxed)]
}

/// Elige por clave. Si no hay ninguna, queda el serval.
pub fn elegir(clave: Option<&str>) {
    ACTUAL.store(TEMAS.iter().position(|t| Some(t.clave) == clave).unwrap_or(0), Ordering::Relaxed);
}

impl Tema {
    /// Dibujo chico para elegirlo.
    pub fn muestra(&self, ctx: &Context) -> TextureHandle {
        textura(ctx, self.clave, self.dibujos[0])
    }
}

pub fn textura(ctx: &Context, n: &str, png: &[u8]) -> TextureHandle {
    let i = eframe::icon_data::from_png_bytes(png).expect("dibujo válido");
    let img = ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba);
    // Con mipmaps, las líneas finas no se rompen al dibujarla pequeña.
    ctx.load_texture(n, img, TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)))
}

pub struct Arte {
    titulo: TextureHandle,
    menu: TextureHandle,
    noche: TextureHandle,
    pareja: TextureHandle,
    fondo: TextureHandle,
    mentita: Option<TextureHandle>,
}

impl Arte {
    pub fn cargar(ctx: &Context) -> Self {
        let t = tema();
        let f = |n: &str, i: usize| textura(ctx, n, t.dibujos[i]);
        Self {
            titulo: textura(ctx, "titulo", TITULO),
            menu: f("menu", 0),
            noche: f("noche", 1),
            pareja: f("pareja", 2),
            fondo: f("fondo", 3),
            mentita: t.extra.map(|m| textura(ctx, "mentita", m)),
        }
    }

    /// Paisaje de toda la ventana: la cubre sin deformarse, apoyado abajo.
    pub fn paisaje(&self, ui: &Ui, caja: Rect) {
        let t = self.fondo.resolution_vec2();
        let e = (caja.width() / t.x).max(caja.height() / t.y);
        let v = caja.size() / (t * e);
        let uv = Rect::from_min_max(pos2(0.5 - v.x / 2.0, 1.0 - v.y), pos2(0.5 + v.x / 2.0, 1.0));
        ui.painter().image(self.fondo.id(), caja, uv, Color32::WHITE);
    }

    pub fn cabecera(&self, ui: &mut Ui, ancho: f32) {
        let t = self.titulo.resolution_vec2();
        ui.add(Image::new(&self.titulo).fit_to_exact_size(vec2(ancho, ancho * t.y / t.x)).alt_text(NOMBRE));
    }

    /// Dibujo al pie del menú, si hay lugar.
    pub fn pie(&self, ui: &mut Ui, ancho: f32, pagina: Pagina) {
        // Quiver acompaña a la cámara y Mentita a los auriculares. Los demás se sientan en el borde.
        let (t, margen, piso) = match (&self.mentita, pagina) {
            (None, _) => (&self.menu, 0.0, 14.0),
            (_, Pagina::Camara | Pagina::Raton | Pagina::Volantes) => (&self.menu, 0.0, 0.0),
            (_, Pagina::Audio | Pagina::Configuracion) => (&self.pareja, 0.0, 0.0),
            // El dibujo de Mentita está cortado abajo: se apoya en el borde de la ventana.
            (Some(m), _) => (m, 14.0, 14.0),
        };
        let tam = t.resolution_vec2() * ((ancho + margen) / t.resolution_vec2().x);
        if ui.available_height() + piso > tam.y {
            let m = ui.max_rect();
            let r = Rect::from_center_size(pos2(m.center().x, m.bottom() + piso - tam.y / 2.0), tam);
            ui.painter().image(t.id(), r, ENTERO, Color32::WHITE);
        }
    }

    pub fn camara_apagada(&self, ui: &mut Ui, caja: Rect) {
        ui.painter().add(epaint::RectShape::filled(caja.shrink(1.0), 8, Color32::WHITE).with_texture(self.noche.id(), ENTERO));
    }

    pub fn conexion(&self, ui: &mut Ui) {
        ui.add(Image::new(&self.pareja).fit_to_exact_size(vec2(500.0, 246.0)));
        ui.add_space(12.0);
    }
}

const ENTERO: Rect = Rect { min: Pos2::ZERO, max: Pos2::new(1.0, 1.0) };

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dibujos_y_contraste() {
        let luz = |c: Color32| {
            let f = |v: u8| ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        };
        let contraste = |a, b| {
            let (a, b): (f32, f32) = (luz(a), luz(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for t in &TEMAS {
            for d in t.dibujos.iter().chain(t.extra.iter()).chain([&TITULO, &ICONO]) {
                let i = eframe::icon_data::from_png_bytes(d).unwrap();
                assert!(i.width.max(i.height) <= 2048, "{}", t.clave);
            }
            // El texto suave se lee sobre cualquier punto del paisaje.
            let i = eframe::icon_data::from_png_bytes(t.dibujos[3]).unwrap();
            let claro = i.rgba.as_chunks::<4>().0.iter().map(|p| Color32::from_rgb(p[0], p[1], p[2])).max_by(|a, b| luz(*a).total_cmp(&luz(*b))).unwrap();
            let pares = [(t.suave, claro), (t.texto, t.fondo), (t.texto, t.elegido), (t.suave, t.panel), (t.pluma, t.panel), (t.sobre_pluma, t.pluma), (t.mal, t.panel), (t.bien, t.panel)];
            for (i, (a, b)) in pares.into_iter().enumerate() {
                assert!(contraste(a, b) >= 4.5, "{} par {i}: {}", t.clave, contraste(a, b));
            }
        }
    }

    #[test]
    fn eleccion_segura() {
        elegir(Some("chitas"));
        assert_eq!(tema().clave, "chitas");
        elegir(Some("no existe"));
        assert_eq!(tema().clave, "serval");
    }
}
