# Build only the two local plugins and install them into the isolated mod home.
[CmdletBinding()]
param([switch]$BuildOnly)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$modHome = Join-Path $env:LOCALAPPDATA 'Discord\phoenix\phoenix-mod'
$pluginDir = Join-Path $modHome 'plugins'
$themeDir = Join-Path $modHome 'themes'
$out = Join-Path $repo 'target\phoenix-mod-plugins'
if (-not $BuildOnly -and (Get-Process -Name Discord -ErrorAction SilentlyContinue)) {
    throw 'Close Discord from the tray before installing plugins.'
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Rust / cargo is required.' }
if ($env:WASM_OPT) {
    if (-not (Get-Command $env:WASM_OPT -ErrorAction SilentlyContinue)) { throw 'WASM_OPT does not identify an executable.' }
} elseif (-not (Get-Command wasm-opt -ErrorAction SilentlyContinue)) {
    throw 'Install Binaryen (wasm-opt) and add it to PATH, or set WASM_OPT to its full executable path.'
}
$stage = Join-Path ([IO.Path]::GetTempPath()) ('phoenix-mod-' + [guid]::NewGuid().ToString('N'))
$oldTarget = $env:CARGO_TARGET_DIR
Push-Location $repo
try {
    # plugin-pack uses this same path for both the host build and wasm output.
    $env:CARGO_TARGET_DIR = Join-Path $repo 'target'
    & cargo run --release --locked -p plugin-pack -- plugins/desktop-themes plugins/translate --out $stage
    if ($LASTEXITCODE -ne 0) { throw "plugin-pack failed: $LASTEXITCODE" }
    $names = @('desktop-themes.wasm', 'translate.wasm')
    foreach ($name in $names) {
        $file = Join-Path $stage $name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing packed plugin: $name" }
        $bytes = [IO.File]::ReadAllBytes($file)
        if ($bytes.Length -lt 8 -or [BitConverter]::ToString($bytes, 0, 8) -ne '00-61-73-6D-0D-00-01-00') {
            throw "Not a WebAssembly component: $name"
        }
    }
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    foreach ($name in $names) { Copy-Item (Join-Path $stage $name) (Join-Path $out $name) -Force }
    if ($BuildOnly) { Write-Host "Built plugins: $out"; return }
    New-Item -ItemType Directory -Path $pluginDir,$themeDir -Force | Out-Null
    foreach ($name in $names) { Copy-Item (Join-Path $out $name) (Join-Path $pluginDir $name) -Force }
    Get-ChildItem (Join-Path $repo 'themes\phoenix-mod') -Filter '*.theme.css' -File | ForEach-Object {
        $dest = Join-Path $themeDir $_.Name
        if (-not (Test-Path -LiteralPath $dest)) { Copy-Item $_.FullName $dest }
    }
    Write-Host "Installed: $pluginDir"
    Write-Host "Themes: $themeDir"
    Get-ChildItem $pluginDir -Filter '*.wasm' | Select-Object Name,Length | Format-Table -AutoSize
} finally {
    Pop-Location
    if ($null -eq $oldTarget) { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue } else { $env:CARGO_TARGET_DIR = $oldTarget }
    Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue
}
