#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod a50;
mod acciones;
mod actualizar;
mod aparatos;
mod audio;
mod auriculares;
mod camara;
mod config;
mod entrada;
mod energia;
mod eq;
mod fondo;
mod marcas;
mod politica;
mod prueba_volante;
mod retorno;
mod raton;
mod razer;
mod tabletas;
mod tema;
mod teclas;
mod ui;
mod volantes;

use eframe::egui;

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "--aplicar" => {
            let c = config::Config::leer();
            // Aparte: esperar a una cámara que no está no debe demorar el mouse ni las teclas.
            let camaras = c.perfiles_iniciales();
            let camaras = std::thread::spawn(move || camara::aplicar_y_salir(camaras));
            if c.en_fondo() {
                if !c.raton_en_fondo() && c.raton != raton::Elegido::default() {
                    let _ = raton::aplicar_una_vez(&c.raton);
                }
                fondo::quedarse(&c);
            } else if c.raton != raton::Elegido::default() {
                let _ = raton::aplicar_una_vez(&c.raton);
            }
            let _ = camaras.join();
            return;
        }
        "--fondo" => return fondo::quedarse(&config::Config::leer()),
        "--diagnostico-camara" => {
            if let Err(e) = camara::diagnostico() {
                println!("  error: {e}");
            }
            return;
        }
        _ => {}
    }
    let c = config::Config::leer();
    tema::elegir(c.tema.as_deref(), &c.personal);
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(tema::NOMBRE)
            .with_icon(tema::icono())
            .with_inner_size([1120.0, if cfg!(debug_assertions) && std::env::var("LUCKY_FOTO").is_ok() { 1000.0 } else { 720.0 }])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    let simulado = arg == "--simular-a50";
    if !simulado {
        actualizar::limpiar();
        config::mudar_inicio();
        fondo::relevar();
    }
    if let Err(e) = eframe::run_native(tema::NOMBRE, opciones, Box::new(move |cc| Ok(Box::new(ui::App::new(cc, simulado))))) {
        rfd::MessageDialog::new()
            .set_title(tema::NOMBRE)
            .set_description(format!("No se pudo abrir la ventana: {e}"))
            .show();
    }
    if ui::REINICIAR.load(std::sync::atomic::Ordering::SeqCst)
        && let Ok(e) = std::env::current_exe()
    {
        let _ = std::process::Command::new(e).spawn();
    }
}
