# Compila LuckyHub y arma lo que se publica. Cierra la app antes.
# El runtime de C va incluido y las rutas de este PC no quedan dentro del programa.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=usuario", "--remap-path-prefix=$PSScriptRoot=app") -join [char]0x1f
$exe = 'F:\Compilacion\LuckyGamingHub\release\lucky-gaming-hub.exe'
$p = 'F:\Compilacion\LuckyGamingHub\publicar'
$t = 'F:\Compilacion\LuckyGamingHub\zip\LuckyHub'
New-Item -ItemType Directory -Force $p, $t | Out-Null
# Lo que se publica. Las versiones hasta la 1.1.1 buscan el programa con el nombre anterior.
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item $exe "$p\LuckyHub.exe" -Force
Copy-Item $exe "$p\LuckyGamingHub.exe" -Force
Copy-Item $exe "$t\LuckyHub.exe" -Force
Copy-Item 'compartir\LEEME.txt', 'compartir\LICENCIAS.txt' $t -Force
Compress-Archive $t "$p\LuckyHub.zip" -Force
# La copia de esta carpeta: el mismo programa, con el tema privado al lado. Así se actualiza como las demás.
Copy-Item $exe 'LuckyHub.exe' -Force
if (Test-Path 'assets\quiver\tema.json') {
    New-Item -ItemType Directory -Force 'temas\quiver' | Out-Null
    foreach ($n in 'tema.json', 'menu.png', 'noche.png', 'pareja.png', 'fondo.png') { Copy-Item "assets\quiver\$n" 'temas\quiver' -Force }
    Copy-Item 'assets\quiver\mentita.png' 'temas\quiver\extra.png' -Force
}
