# Compila LuckyGamingHub y arma el zip para compartir. Cierra la app antes.
# El runtime de C va incluido y las rutas de este PC no quedan dentro del programa.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$env:USERPROFILE=usuario", "--remap-path-prefix=$PSScriptRoot=app") -join [char]0x1f
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Copy-Item 'F:\Compilacion\LuckyGamingHub\release\lucky-gaming-hub.exe' 'LuckyGamingHub.exe' -Force
$t = 'F:\Compilacion\LuckyGamingHub\zip\LuckyGamingHub'
New-Item -ItemType Directory -Force $t | Out-Null
Copy-Item 'LuckyGamingHub.exe', 'compartir\LEEME.txt', 'compartir\LICENCIAS.txt' $t -Force
Compress-Archive $t 'LuckyGamingHub.zip' -Force
