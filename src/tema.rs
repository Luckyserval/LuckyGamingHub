//! Nombre de la app y temas: colores y dibujos. El tema se elige en Configuración.

use crate::ui::Pagina;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, RwLock};
use windows::core::{PCWSTR, w};

pub const NOMBRE: &str = "LuckyHub";
/// Entrada de inicio con Windows, y las de los nombres anteriores.
pub const REGISTRO: PCWSTR = w!("LuckyHub");
pub const REGISTROS_VIEJOS: [PCWSTR; 3] = [w!("LuckyGamingHub"), w!("QuiverAstroKiyo"), w!("AstroKiyo")];
/// Aviso del proceso de fondo, y los de los nombres anteriores.
pub const AVISO: PCWSTR = w!(r"Local\LuckyHub-fondo");
pub const AVISOS: [PCWSTR; 4] = [AVISO, w!(r"Local\LuckyGamingHub-fondo"), w!(r"Local\QuiverAstroKiyo-fondo"), w!(r"Local\AstroKiyo-fondo")];

#[derive(Clone, Copy)]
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
    /// Fondo de los botones comunes.
    pub boton: Color32,
    /// Dibujo del menú, cámara apagada, pareja y paisaje de la ventana.
    dibujos: Option<[&'static [u8]; 4]>,
    /// Otro personaje para el menú, si el tema tiene dos.
    extra: Option<&'static [u8]>,
}

/// El nombre y el ícono son los mismos en todos los temas.
const TITULO: &[u8] = include_bytes!("../assets/lucky/titulo.png");
const ICONO: &[u8] = include_bytes!("../assets/lucky/icono.png");

pub fn icono() -> IconData {
    eframe::icon_data::from_png_bytes(ICONO).expect("ícono válido")
}

const BOTON: Color32 = Color32::from_gray(60);

macro_rules! dibujos {
    ($d:literal) => {
        Some([
            include_bytes!(concat!("../assets/", $d, "/menu.png")),
            include_bytes!(concat!("../assets/", $d, "/noche.png")),
            include_bytes!(concat!("../assets/", $d, "/pareja.png")),
            include_bytes!(concat!("../assets/", $d, "/fondo.png")),
        ])
    };
}

const fn c(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Los de la app y los de la carpeta `temas`, al lado del programa.
pub static TEMAS: LazyLock<Vec<Tema>> = LazyLock::new(|| {
    let carpeta = std::env::current_exe().unwrap_or_default().with_file_name("temas");
    INCLUIDOS.iter().copied().chain(agregados(&carpeta)).collect()
});

/// Un tema por subcarpeta: `tema.json` con el nombre y los colores, los cuatro dibujos en PNG y, si
/// tiene dos personajes, `extra.png`. Actualizar cambia solo el programa: estos quedan. Los que
/// están mal o repiten la clave de otro se saltean.
fn agregados(carpeta: &Path) -> Vec<Tema> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(carpeta).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    l.sort();
    l.iter().filter_map(|p| agregado(p)).filter(|t| t.clave != PERSONAL && INCLUIDOS.iter().all(|i| i.clave != t.clave)).collect()
}

fn agregado(p: &Path) -> Option<Tema> {
    let j: std::collections::BTreeMap<String, String> = serde_json::from_slice(&std::fs::read(p.join("tema.json")).ok()?).ok()?;
    let color = |n: &str| u32::from_str_radix(j.get(n)?.strip_prefix('#')?, 16).ok().filter(|v| *v <= 0xFFFFFF).map(c);
    // Se leen una vez y duran lo mismo que la app.
    let leer = |n: &str| {
        let d = std::fs::read(p.join(n)).ok().filter(|d| eframe::icon_data::from_png_bytes(d).is_ok())?;
        Some(&*Box::leak(d.into_boxed_slice()))
    };
    let texto = |t: String| &*Box::leak(t.into_boxed_str());
    Some(Tema {
        fondo: color("fondo")?,
        panel: color("panel")?,
        borde: color("borde")?,
        texto: color("texto")?,
        suave: color("suave")?,
        pluma: color("pluma")?,
        sobre_pluma: color("sobre_pluma")?,
        elegido: color("elegido")?,
        flecha: color("flecha")?,
        bien: color("bien")?,
        mal: color("mal")?,
        boton: color("boton")?,
        dibujos: Some([leer("menu.png")?, leer("noche.png")?, leer("pareja.png")?, leer("fondo.png")?]),
        extra: leer("extra.png"),
        nombre: texto(j.get("nombre")?.clone()),
        clave: texto(p.file_name()?.to_str()?.into()),
    })
}

const INCLUIDOS: &[Tema] = &[
    // El de la primera vez. Pradera, monedas de oro y tréboles.
    Tema {
        clave: "treboles",
        nombre: "Tréboles y oro",
        fondo: c(0x10211A),
        panel: c(0x1A3026),
        borde: c(0x3B5F48),
        texto: c(0xF6F3DC),
        suave: c(0xB3C8A8),
        pluma: c(0xF5C84A),
        sobre_pluma: c(0x2A1E04),
        elegido: c(0x2F6E38),
        flecha: c(0x9BE03A),
        bien: c(0x8AD46A),
        mal: c(0xFF9080),
        boton: c(0x2F5145),
        dibujos: dibujos!("treboles"),
        extra: None,
    },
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
        boton: BOTON,
        dibujos: dibujos!("serval"),
        extra: None,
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
        boton: BOTON,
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
        boton: BOTON,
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
        boton: BOTON,
        dibujos: dibujos!("chitas"),
        extra: None,
    },
];

/// Clave del tema de la primera vez, y la del que arma cada uno.
pub const INICIAL: &str = "treboles";
pub const PERSONAL: &str = "personal";

/// Qué hay detrás de todo en el tema personalizado.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Paisaje {
    #[default]
    Liso,
    /// El de otro tema, por clave.
    De(String),
    Imagen(PathBuf),
}

/// Colores y dibujos elegidos a mano. Los colores son rojo, verde y azul.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Personal {
    pub fondo: [u8; 3],
    pub panel: [u8; 3],
    pub borde: [u8; 3],
    pub texto: [u8; 3],
    pub suave: [u8; 3],
    pub pluma: [u8; 3],
    pub boton: [u8; 3],
    pub elegido: [u8; 3],
    pub flecha: [u8; 3],
    pub bien: [u8; 3],
    pub mal: [u8; 3],
    pub paisaje: Paisaje,
    /// Cuánto tapa el color de fondo a la imagen, en porcentaje.
    pub sombra: u8,
    /// Tema del que salen los dibujos; `None` es sin dibujos.
    pub dibujos: Option<String>,
}

impl Default for Personal {
    fn default() -> Self {
        // Neutro, para empezar de cero.
        let g = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
        Self { fondo: g(0x15171C), panel: g(0x20242C), borde: g(0x3A4150), texto: g(0xF1F3F7), suave: g(0xAEB6C4), pluma: g(0x6CB6FF), boton: g(0x353C4A), elegido: g(0x2C5C94), flecha: g(0xFFB454), bien: g(0x7DCB82), mal: g(0xFF8A80), paisaje: Paisaje::Liso, sombra: 55, dibujos: None }
    }
}

impl Personal {
    /// Los colores de un tema de la app, para partir de ahí. Los dibujos quedan como estaban.
    pub fn copiar(&mut self, t: &Tema) {
        let g = |c: Color32| [c.r(), c.g(), c.b()];
        (self.fondo, self.panel, self.borde, self.texto, self.suave, self.pluma) = (g(t.fondo), g(t.panel), g(t.borde), g(t.texto), g(t.suave), g(t.pluma));
        (self.boton, self.elegido, self.flecha, self.bien, self.mal) = (g(t.boton), g(t.elegido), g(t.flecha), g(t.bien), g(t.mal));
    }

    fn tema(&self) -> Tema {
        let c = |v: [u8; 3]| Color32::from_rgb(v[0], v[1], v[2]);
        let pluma = c(self.pluma);
        // El texto de los botones principales es el que mejor se lee sobre el color elegido.
        let (claro, oscuro) = (Color32::WHITE, Color32::from_gray(16));
        let sobre_pluma = if contraste(claro, pluma) > contraste(oscuro, pluma) { claro } else { oscuro };
        let de = self.dibujos.as_deref().and_then(por_clave);
        Tema { clave: PERSONAL, nombre: "Personalizado", fondo: c(self.fondo), panel: c(self.panel), borde: c(self.borde), texto: c(self.texto), suave: c(self.suave), pluma, sobre_pluma, elegido: c(self.elegido), flecha: c(self.flecha), bien: c(self.bien), mal: c(self.mal), boton: c(self.boton), dibujos: de.and_then(|t| t.dibujos), extra: de.and_then(|t| t.extra) }
    }

    /// Lo que costaría leer con estos colores.
    pub fn cuesta_leer(&self) -> Vec<&'static str> {
        let t = self.tema();
        [("el texto sobre el fondo", t.texto, t.fondo), ("el texto en las tarjetas", t.texto, t.panel), ("el texto en los botones", t.texto, t.boton), ("el texto de lo elegido", t.texto, t.elegido), ("el texto suave", t.suave, t.panel), ("el color principal", t.pluma, t.panel)]
            .into_iter()
            .filter(|(_, a, b)| contraste(*a, *b) < 3.0)
            .map(|x| x.0)
            .collect()
    }
}

/// El tema propio tal como quedaría, para mostrarlo entre los demás.
pub fn personalizado(p: &Personal) -> Tema {
    p.tema()
}

/// Cuánto se distinguen dos colores: de 1 a 21. Con 4,5 se lee bien.
fn contraste(a: Color32, b: Color32) -> f32 {
    let (a, b) = (luz(a), luz(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn luz(c: Color32) -> f32 {
    let f = |v: u8| ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
    0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
}

fn por_clave(clave: &str) -> Option<&'static Tema> {
    TEMAS.iter().find(|t| t.clave == clave)
}

static ACTUAL: RwLock<Tema> = RwLock::new(INCLUIDOS[0]);

/// Tema en uso.
pub fn tema() -> Tema {
    *ACTUAL.read().unwrap()
}

/// Elige por clave. Si no existe, queda el de la primera vez.
pub fn elegir(clave: Option<&str>, p: &Personal) {
    let t = if clave == Some(PERSONAL) { p.tema() } else { *clave.and_then(por_clave).unwrap_or(&TEMAS[0]) };
    *ACTUAL.write().unwrap() = t;
}

impl Tema {
    /// Dibujo chico para elegirlo.
    pub fn muestra(&self, ctx: &Context) -> Option<TextureHandle> {
        self.dibujos.map(|d| textura(ctx, self.clave, d[0]))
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
    /// Menú, cámara apagada y pareja.
    dibujos: Option<[TextureHandle; 3]>,
    fondo: Option<TextureHandle>,
    /// Cuánto tapa el color de fondo al paisaje, de 0 a 1.
    sombra: f32,
    otro: Option<TextureHandle>,
    /// Por qué no se pudo mostrar la imagen elegida.
    pub error: Option<String>,
}

impl Arte {
    pub fn cargar(ctx: &Context, p: &Personal) -> Self {
        let t = tema();
        let propio = t.clave == PERSONAL;
        let mut error = None;
        let de = |t: &Tema| t.dibujos.map(|d| textura(ctx, "fondo", d[3]));
        let fondo = match &p.paisaje {
            _ if !propio => de(&t),
            Paisaje::Liso => None,
            Paisaje::De(c) => por_clave(c).and_then(de),
            Paisaje::Imagen(r) => match imagen(r) {
                Ok(i) => Some(ctx.load_texture("fondo", i, TextureOptions::LINEAR)),
                Err(e) => {
                    error = Some(format!("No se pudo abrir la imagen del fondo: {e}"));
                    None
                }
            },
        };
        Self {
            titulo: textura(ctx, "titulo", TITULO),
            dibujos: t.dibujos.map(|d| [textura(ctx, "menu", d[0]), textura(ctx, "noche", d[1]), textura(ctx, "pareja", d[2])]),
            fondo,
            sombra: if propio { p.sombra.min(100) as f32 / 100.0 } else { 0.0 },
            otro: t.extra.map(|m| textura(ctx, "otro", m)),
            error,
        }
    }

    /// Cambia el velo sin volver a leer la imagen.
    pub fn velar(&mut self, sombra: u8) {
        self.sombra = sombra.min(100) as f32 / 100.0;
    }

    /// Paisaje de toda la ventana: la cubre sin deformarse, apoyado abajo.
    pub fn paisaje(&self, ui: &Ui, caja: Rect) {
        ui.painter().rect_filled(caja, 0, tema().fondo);
        let Some(fondo) = &self.fondo else { return };
        let t = fondo.resolution_vec2();
        let e = (caja.width() / t.x).max(caja.height() / t.y);
        let v = caja.size() / (t * e);
        let uv = Rect::from_min_max(pos2(0.5 - v.x / 2.0, 1.0 - v.y), pos2(0.5 + v.x / 2.0, 1.0));
        ui.painter().image(fondo.id(), caja, uv, Color32::WHITE);
        if self.sombra > 0.0 {
            ui.painter().rect_filled(caja, 0, tema().fondo.gamma_multiply(self.sombra));
        }
    }

    pub fn cabecera(&self, ui: &mut Ui, ancho: f32) {
        let t = self.titulo.resolution_vec2();
        ui.add(Image::new(&self.titulo).fit_to_exact_size(vec2(ancho, ancho * t.y / t.x)).alt_text(NOMBRE));
    }

    /// Dibujo al pie del menú, si hay lugar.
    pub fn pie(&self, ui: &mut Ui, ancho: f32, pagina: Pagina) {
        let Some([menu, _, pareja]) = &self.dibujos else { return };
        // Con dos personajes, uno acompaña a la cámara y el otro a los auriculares. Los demás se sientan en el borde.
        let (t, margen, piso) = match (&self.otro, pagina) {
            (None, _) => (menu, 0.0, 14.0),
            (_, Pagina::Camara | Pagina::Raton | Pagina::Volantes | Pagina::Tabletas) => (menu, 0.0, 0.0),
            (_, Pagina::Audio | Pagina::Configuracion) => (pareja, 0.0, 0.0),
            // El segundo dibujo está cortado abajo: se apoya en el borde de la ventana.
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
        if let Some([_, noche, _]) = &self.dibujos {
            ui.painter().add(epaint::RectShape::filled(caja.shrink(1.0), 8, Color32::WHITE).with_texture(noche.id(), ENTERO));
        }
    }

    pub fn conexion(&self, ui: &mut Ui) {
        let Some([_, _, pareja]) = &self.dibujos else { return };
        ui.add(Image::new(pareja).fit_to_exact_size(vec2(500.0, 246.0)));
        ui.add_space(12.0);
    }
}

/// Cualquier imagen que Windows sepa abrir, achicada si hace falta.
fn imagen(ruta: &Path) -> Result<ColorImage, String> {
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;
    const MAXIMO: u32 = 2560;
    let leer = || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let cuadro = f.CreateDecoderFromFilename(&windows::core::HSTRING::from(ruta), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        cuadro.GetSize(&mut w, &mut h)?;
        let k = (MAXIMO as f64 / w.max(h).max(1) as f64).min(1.0);
        let (w, h) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        let chica = f.CreateBitmapScaler()?;
        chica.Initialize(&cuadro, w, h, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&chica, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut b = vec![0u8; w as usize * h as usize * 4];
        c.CopyPixels(std::ptr::null(), w * 4, &mut b)?;
        windows::core::Result::Ok(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &b))
    };
    leer().map_err(|e| e.message())
}

const ENTERO: Rect = Rect { min: Pos2::ZERO, max: Pos2::new(1.0, 1.0) };

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dibujos_y_contraste() {
        for t in TEMAS.iter() {
            let dibujos = t.dibujos.unwrap();
            for d in dibujos.iter().chain(t.extra.iter()).chain([&TITULO, &ICONO]) {
                let i = eframe::icon_data::from_png_bytes(d).unwrap();
                assert!(i.width.max(i.height) <= 2048, "{}", t.clave);
            }
            // El texto suave se lee sobre cualquier punto del paisaje.
            let i = eframe::icon_data::from_png_bytes(dibujos[3]).unwrap();
            let claro = i.rgba.as_chunks::<4>().0.iter().map(|p| Color32::from_rgb(p[0], p[1], p[2])).max_by(|a, b| luz(*a).total_cmp(&luz(*b))).unwrap();
            let pares = [(t.suave, claro), (t.texto, t.fondo), (t.texto, t.elegido), (t.suave, t.panel), (t.pluma, t.panel), (t.sobre_pluma, t.pluma), (t.mal, t.panel), (t.bien, t.panel)];
            for (i, (a, b)) in pares.into_iter().enumerate() {
                assert!(contraste(a, b) >= 4.5, "{} par {i}: {}", t.clave, contraste(a, b));
            }
        }
    }

    #[test]
    fn eleccion_segura() {
        let mut p = Personal::default();
        elegir(Some("chitas"), &p);
        assert_eq!(tema().clave, "chitas");
        p.pluma = [250, 240, 90];
        p.dibujos = Some("gatos".into());
        elegir(Some(PERSONAL), &p);
        assert_eq!((tema().pluma, tema().sobre_pluma), (Color32::from_rgb(250, 240, 90), Color32::from_gray(16)));
        assert!(tema().dibujos.is_some());
        elegir(Some("no existe"), &p);
        assert_eq!(tema().clave, INICIAL);
        elegir(None, &p);
        assert_eq!(tema().clave, INICIAL);
    }

    #[test]
    fn personalizado() {
        let mut p = Personal::default();
        assert!(p.cuesta_leer().is_empty() && p.tema().dibujos.is_none());
        p.boton = p.texto;
        assert_eq!(p.cuesta_leer(), ["el texto en los botones"]);
        for t in TEMAS.iter() {
            p.copiar(t);
            assert!(p.cuesta_leer().is_empty(), "{}", t.clave);
        }
        let t = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Personal>(&t).unwrap(), p);
    }

    #[test]
    fn imagen_de_cualquier_tipo() {
        let r = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/gatos/fondo.png");
        let i = imagen(&r).unwrap();
        assert_eq!(i.resolution(), [1600, 1000]);
        assert!(imagen(Path::new("no existe.jpg")).is_err());
    }

    #[test]
    fn temas_agregados() {
        let base = std::env::current_exe().unwrap().with_file_name(format!("prueba-temas-{}", std::process::id()));
        let de = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/gatos");
        let colores: String = ["fondo", "panel", "borde", "texto", "suave", "pluma", "sobre_pluma", "elegido", "flecha", "bien", "mal", "boton"].iter().map(|n| format!(r##","{n}":"#102030""##)).collect();
        let json = format!(r#"{{"nombre":"Mío"{colores}}}"#);
        // Uno bien, uno con un dibujo roto, uno sin colores y uno que repite una clave de la app.
        for n in ["mio", "roto", "vacio", "gatos"] {
            let d = base.join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("tema.json"), if n == "vacio" { "{}" } else { &json }).unwrap();
            for i in ["menu", "noche", "pareja", "fondo"] {
                std::fs::copy(de.join(format!("{i}.png")), d.join(format!("{i}.png"))).unwrap();
            }
        }
        std::fs::write(base.join("roto/noche.png"), "nada").unwrap();
        let l = agregados(&base);
        std::fs::remove_dir_all(&base).unwrap();
        assert_eq!(l.iter().map(|t| (t.clave, t.nombre, t.fondo)).collect::<Vec<_>>(), [("mio", "Mío", c(0x102030))]);
        assert!(agregados(&base).is_empty());
    }

    /// Lo que se publica no lleva el tema privado.
    #[test]
    fn copia_privada_aparte() {
        assert!(INCLUIDOS.iter().all(|t| t.clave != "quiver"));
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/quiver");
        if d.exists() {
            assert_eq!(agregado(&d).unwrap().nombre, "Quiver y Mentita");
        }
    }
}
