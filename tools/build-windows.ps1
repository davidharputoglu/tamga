# Construction de TAMGA pour Windows — Building TAMGA for Windows
#
#   1. Le lanceur des installateurs Windows (winstub) ;
#   2. tamga.exe (l'application) et tamga-cli.exe (l'outil en ligne de commande) ;
#   3. TAMGA fabrique lui-même son installateur (setup.exe) et sa version portable.
#
# Sur Windows, avec Rust, Node.js et les outils de compilation de Visual Studio :
#   powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1 [-Out dist]

param([string]$Out = "dist")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Step($text) { Write-Host "`n=== $text ===" -ForegroundColor Cyan }
function Check() { if ($LASTEXITCODE -ne 0) { throw "échec / failed (code $LASTEXITCODE)" } }

$full = (node -p "require('./package.json').version").Trim()
$version = $full -replace '\.0$', ''

Step "Lanceur des installateurs Windows (winstub)"
cargo build --release --manifest-path winstub/Cargo.toml; Check
$env:TAMGA_WINSTUB = Join-Path $root "winstub\target\release\tamga-winstub.exe"
Get-Item $env:TAMGA_WINSTUB | Format-Table Name, Length

Step "Outil en ligne de commande (tamga-cli.exe)"
cargo build --release --manifest-path core/Cargo.toml --bin tamga-cli; Check
$cli = Join-Path $root "core\target\release\tamga-cli.exe"

Step "Application (tamga.exe)"
npm ci; Check
npx tauri build --no-bundle; Check
$exe = Join-Path $root "src-tauri\target\release\tamga.exe"
Get-Item $exe | Format-Table Name, Length

Step "Installateur et version portable, fabriqués par TAMGA"
$build = Join-Path $root "build-win"
Remove-Item -Recurse -Force $build -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force "$build\TAMGA", "$build\out" | Out-Null
Copy-Item $exe "$build\TAMGA\tamga.exe"
Copy-Item LICENSE "$build\TAMGA\LICENSE.txt"
& $cli windows "$build\TAMGA" --exe tamga.exe --name tamga --title TAMGA --version $version `
  --publisher "David HARPUTOGLU" --url "https://github.com/davidharputoglu/tamga" `
  --icon src-tauri\icons\icon.png --license LICENSE --out "$build\out"; Check

New-Item -ItemType Directory -Force $Out | Out-Null
Move-Item -Force "$build\out\tamga-$version-setup.exe" "$Out\tamga-$version-windows-x64-setup.exe"
Move-Item -Force "$build\out\tamga-$version-portable.exe" "$Out\tamga-$version-windows-x64-portable.exe"
Get-ChildItem $Out -Filter "tamga-*-windows-*" | Format-Table Name, Length
