# LuckyHub

App de Windows en Rust para webcams USB (probada con la **Razer Kiyo**, `1532:0E03`) y los auriculares **ASTRO A50 de 4.ª generación** (base `9886:002C`, interruptor en PC).

- `src/camara.rs`: controles y video de cualquier webcam UVC (Media Foundation). Los perfiles se guardan por modelo.
- `src/a50.rs`: protocolo HID de la base. Lee la advertencia del principio antes de cambiarlo.
- `src/audio.rs`: salidas y micrófonos de Windows (Core Audio).
- `src/prueba_volante.rs`: la prueba guiada de volantes y pedales, y su resumen.
- `src/retorno.rs`: el micrófono que el propio auricular mezcla en la salida, buscado en `IDeviceTopology`.
- `src/politica.rs`: «Escuchar», formato, mejoras y modo exclusivo, con la interfaz interna `IPolicyConfig` del panel de sonido (sin documentar: puede cambiar con Windows).
- `src/raton.rs`: mouse Logitech G309 por HID++ (batería, DPI, frecuencia y botones), sin OpenLogi abierto. `src/acciones.rs`: qué hace cada botón. `src/fondo.rs`: proceso sin ventana (`--fondo`) que los mantiene con la app cerrada. Protocolo tomado de [OpenLogi](https://github.com/AprilNEA/OpenLogi) (Apache-2.0).
- `src/razer/`: mouses y teclados Razer (batería, DPI, frecuencia, luces). `modelos.rs` es una tabla de datos: solo se le habla a los modelos que figuran ahí. Datos de [OpenRazer](https://openrazer.github.io), código propio. Sin probar con aparatos reales.
- `src/teclas.rs`: teclas reasignadas, macros y mapa de calor con un gancho de teclado de Windows, para cualquier marca; no escribe nada en el teclado. El conteo va a `calor.json`: solo cantidades por tecla. `src/ui_teclado.rs`: su página y la prueba de velocidad.
- `src/auriculares.rs`: reconoce auriculares por USB y por el nombre que les da Windows (`PISTAS`); batería y voz propia en los Logitech, con datos de [HeadsetControl](https://github.com/Sapd/HeadsetControl) y código propio. Sin probar con aparatos reales.
- `src/aparatos.rs`: lista de aparatos HID; se vuelve a consultar solo cuando Windows dice que se conectó o desconectó algo, porque preguntarle el nombre a cada uno tarda y demora la lectura del volante.
- `src/volantes.rs`: volantes, pedales y cambios de cualquier marca, leídos con el formato HID que describe cada uno; aprende qué eje es cada pedal. Cada aparato se lee en su propio hilo, apenas llega cada mensaje. Solo a los Logitech conocidos se les escribe (giro, centrado, fuerza), con datos del núcleo de Linux y código propio. `src/ui_volantes.rs`: su página. Sin probar con aparatos reales.
- `src/marcas.rs`: marca de un mouse según su fabricante USB o su nombre. Los que usan chips genéricos no informan la marca.
- `src/tabletas/`: tabletas gráficas. `informes.rs` (lectura de cada familia) y `assets/tabletas.json` derivan de [OpenTabletDriver](https://github.com/OpenTabletDriver/OpenTabletDriver) y son LGPL-3.0; el JSON se rehace con `assets/hacer-tabletas.py`. `salida.rs` crea el lápiz de Windows. Sin activarlo, a la tableta no se le escribe nada. `src/ui_tabletas.rs`: su página. Sin probar con aparatos reales; `cargo test lapiz_real -- --ignored` prueba solo la parte de Windows.
- `src/energia.rs`: planes de energía de Windows.
- `src/eq.rs`: curvas y archivos `.astroeq`. `src/ui.rs`: interfaz (egui). `src/config.rs`: preferencias, junto al programa o en `%APPDATA%\LuckyHub` si ahí se perderían.

Compilar: `compilar.ps1`. Pruebas: `cargo test`; con la cámara: `cargo test -- --ignored --test-threads=1`.

Temas: `src/tema.rs`; se eligen en Configuración. La entrada animada está en `src/entrada.rs` (un trébol que se abre), la hoja en `assets/hacer-hoja.py` y las letras en `assets/hacer-serval.py`. Serval, gatos, fennecs y chitas son dibujos propios (`assets/gatos/hacer.py`, `assets/hacer-animales.py`). El nombre y el ícono son iguales en todos los temas y salen de las ilustraciones de Lucky (`assets/hacer-recortes.py`, después `hacer-animales.py nombre`). El paisaje de cada tema lo dibuja `assets/hacer-fondos.py` (y el tema de tréboles entero, `assets/hacer-treboles.py`); ya sale oscurecido para que el texto se lea.

Temas agregados: la app también carga los de la carpeta `temas`, al lado del programa (formato en `tema::agregados`). La copia de esta carpeta usa eso para un tema que no se publica: `compilar.ps1` lo copia de `assets/quiver/`, que está fuera del repositorio. El programa es el mismo que se publica, así que se actualiza igual y el tema queda.

Ventana y teclado: `teclas::soltar_crudo` es necesario. La ventana (winit) registra el teclado en crudo y, con ella al frente, eso anula los ganchos del mismo proceso.

Actualizaciones: `src/actualizar.rs` consulta la última versión de `Luckyserval/LuckyGamingHub` en GitHub. Para publicar: subir el número en `Cargo.toml`, correr `compilar.ps1` y crear la versión `vX.Y.Z` con los tres archivos de `F:\Compilacion\LuckyGamingHub\publicar`. La app se llamaba LuckyGamingHub: el repositorio y una copia del programa conservan ese nombre porque las versiones hasta la 1.1.1 no aceptan otro. Después, `cargo test publicada -- --ignored` baja lo publicado y lo comprueba.

Opciones: `--simular-a50 [camaras|eq|mic|audio|opciones|raton|razer|teclado|macros|calor|velocidad|auriculares|sonido|estado|volantes|tabletas|configuracion|mezcla|base|conectar|energia]` (interfaz sin tocar ningún aparato; el tercer argumento es la clave del tema; con `LUCKY_FOTO=ruta` una compilación de desarrollo guarda la ventana y sale, aunque la pantalla no la muestre; `LUCKY_BAJAR=píxeles` baja la página de tabletas o la de volantes, `LUCKY_PRUEBA=1` muestra una prueba de pedales terminada y `LUCKY_PRUEBA=fuerza` una de volante, `LUCKY_ESPERA=segundos` demora la foto y `LUCKY_RETORNO=1` muestra el retorno del micrófono aunque ningún aparato lo tenga), `--aplicar` (aplica el perfil de cada cámara y sale), `--diagnostico-camara`.

El protocolo parte de [eh-fifty](https://github.com/tdryer/eh-fifty) y [astro-a50-control](https://github.com/demoriaan/astro-a50-control), ambos MIT. Proyecto independiente, sin relación con Razer, ASTRO, Logitech, Royal Kludge ni Redragon.

La ilustración de Lucky (`assets/lucky/`) es de su artista (firma visible: YUYUNIIIX) y no se incluye en ninguna licencia de código.

Sin brillo de luces a propósito: la base guarda el valor (orden `75`), pero las luces no cambian ni al reiniciarla (comprobado el 2026-12-25). eh-fifty marca también el apagado automático (`74`) como sin efecto; falta comprobarlo.
