# LuckyGamingHub

App de Windows en Rust para webcams USB (probada con la **Razer Kiyo**, `1532:0E03`) y los auriculares **ASTRO A50 de 4.ª generación** (base `9886:002C`, interruptor en PC).

- `src/camara.rs`: controles y video de cualquier webcam UVC (Media Foundation). Los perfiles se guardan por modelo.
- `src/a50.rs`: protocolo HID de la base. Lee la advertencia del principio antes de cambiarlo.
- `src/audio.rs`: salidas y micrófonos de Windows (Core Audio).
- `src/politica.rs`: «Escuchar», formato, mejoras y modo exclusivo, con la interfaz interna `IPolicyConfig` del panel de sonido (sin documentar: puede cambiar con Windows).
- `src/raton.rs`: mouse Logitech G309 por HID++ (batería, DPI, frecuencia y botones), sin OpenLogi abierto. `src/acciones.rs`: qué hace cada botón. `src/fondo.rs`: proceso sin ventana (`--fondo`) que los mantiene con la app cerrada. Protocolo tomado de [OpenLogi](https://github.com/AprilNEA/OpenLogi) (Apache-2.0).
- `src/razer/`: mouses y teclados Razer (batería, DPI, frecuencia, luces). `modelos.rs` es una tabla de datos: solo se le habla a los modelos que figuran ahí. Datos de [OpenRazer](https://openrazer.github.io), código propio. Sin probar con aparatos reales.
- `src/teclas.rs`: teclas reasignadas, macros y mapa de calor con un gancho de teclado de Windows, para cualquier marca; no escribe nada en el teclado. El conteo va a `calor.json`: solo cantidades por tecla. `src/ui_teclado.rs`: su página y la prueba de velocidad.
- `src/auriculares.rs`: reconoce auriculares Razer, Logitech, ASTRO y Redragon; batería y voz propia en los Logitech, con datos de [HeadsetControl](https://github.com/Sapd/HeadsetControl) y código propio. Sin probar con aparatos reales.
- `src/aparatos.rs`: lista de aparatos HID; se vuelve a consultar solo cuando Windows dice que se conectó o desconectó algo, porque preguntarle el nombre a cada uno tarda y demora la lectura del volante.
- `src/volantes.rs`: volantes, pedales y cambios de cualquier marca, leídos con el formato HID que describe cada uno; aprende qué eje es cada pedal. Cada aparato se lee en su propio hilo, apenas llega cada mensaje. Solo a los Logitech conocidos se les escribe (giro, centrado, fuerza), con datos del núcleo de Linux y código propio. `src/ui_volantes.rs`: su página. Sin probar con aparatos reales.
- `src/energia.rs`: planes de energía de Windows.
- `src/eq.rs`: curvas y archivos `.astroeq`. `src/ui.rs`: interfaz (egui). `src/config.rs`: preferencias, junto al programa o en `%APPDATA%\LuckyGamingHub` si ahí se perderían.

Compilar: `compilar.ps1`. Pruebas: `cargo test`; con la cámara: `cargo test -- --ignored --test-threads=1`.

Temas: `src/tema.rs`; se eligen en Configuración. La entrada animada está en `src/entrada.rs` y sus dibujos en `assets/hacer-serval.py`. Serval, gatos, fennecs y chitas son dibujos propios (`assets/gatos/hacer.py`, `assets/hacer-animales.py`). El nombre y el ícono son iguales en todos los temas y salen de las ilustraciones de Lucky (`assets/hacer-recortes.py`, después `hacer-animales.py nombre`). El paisaje de cada tema lo dibuja `assets/hacer-fondos.py`; ya sale oscurecido para que el texto se lea.

Actualizaciones: `src/actualizar.rs` consulta la última versión de `Luckyserval/LuckyGamingHub` en GitHub. Para publicar: subir el número en `Cargo.toml`, correr `compilar.ps1` y crear la versión `vX.Y.Z` con `LuckyGamingHub.exe` y `LuckyGamingHub.zip`. Después, `cargo test publicada -- --ignored` baja lo publicado y lo comprueba.

Opciones: `--simular-a50 [camaras|eq|mic|audio|opciones|raton|razer|teclado|macros|calor|velocidad|auriculares|sonido|estado|volantes|configuracion|mezcla|base|conectar|energia]` (interfaz sin tocar ningún aparato; el tercer argumento es la clave del tema), `--aplicar` (aplica el perfil de cada cámara y sale), `--diagnostico-camara`.

El protocolo parte de [eh-fifty](https://github.com/tdryer/eh-fifty) y [astro-a50-control](https://github.com/demoriaan/astro-a50-control), ambos MIT. Proyecto independiente, sin relación con Razer, ASTRO, Logitech, Royal Kludge ni Redragon.

Las ilustraciones de Quiver, Mentita y Lucky (`assets/`) son de sus artistas (firmas visibles: CosmicCrayón, Insomnia y YUYUNIIIX) y no se incluyen en ninguna licencia de código.

Sin brillo de luces a propósito: la base guarda el valor (orden `75`), pero las luces no cambian ni al reiniciarla (comprobado el 2026-12-25). eh-fifty marca también el apagado automático (`74`) como sin efecto; falta comprobarlo.
