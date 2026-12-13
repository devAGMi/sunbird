# Local smoke test; no installer or downloads.
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$root = Join-Path $env:LOCALAPPDATA 'Discord'
$build = Get-ChildItem -LiteralPath $root -Directory |
    Where-Object { $_.Name -match '^phoenix-\d+(\.\d+)+$' -and (Test-Path (Join-Path $_.FullName 'discord-packaging.json')) } |
    Sort-Object { [version]($_.Name.Substring(8)) } -Descending |
    Select-Object -First 1
if (-not $build) { throw 'No official Phoenix build found.' }
$manifest = Get-Content (Join-Path $build.FullName 'discord-packaging.json') -Raw | ConvertFrom-Json
if ($manifest.channel -ne 'stable' -or $manifest.runtime_executable -ne 'Discord.exe') { throw 'Unexpected packaging.' }
$exe = Join-Path $build.FullName 'Discord.exe'
if ((Get-AuthenticodeSignature $exe).Status -ne 'Valid') { throw 'Invalid Authenticode signature.' }
if ((Get-FileHash $exe -Algorithm SHA256).Hash -ne 'FAC6BD3E5632A0A7F4CD810A9B1DB23590EDA81123A78BDD0446C4794746D1BC') {
    throw 'Unvalidated build; rerun the static compatibility check before proceeding.'
}
$launcher = Join-Path $repo 'target\release\phoenix-inject.exe'
$dll = Join-Path $repo 'target\release\phoenix.dll'
foreach ($file in @($launcher,$dll)) { if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Build output missing: $file" } }
if (Get-Process -Name Discord -ErrorAction SilentlyContinue) { throw 'Close Discord from the tray before testing.' }
$modHome = Join-Path $root 'phoenix\phoenix-mod'
New-Item -ItemType Directory -Path $modHome -Force | Out-Null
if (-not (Test-Path (Join-Path $modHome 'launcher.conf'))) {
    @('onboarded=true','auto_start=false','start_minimized=false','auto_update=false','patch_build_expiry=false','developer_mode=false','channel=stable') |
        Set-Content (Join-Path $modHome 'launcher.conf') -Encoding ascii
}
$env:PHOENIX_HOME = $modHome
Remove-Item Env:SUNBIRD_GATE_ONLY -ErrorAction SilentlyContinue
Remove-Item Env:SUNBIRD_DEVTOOLS -ErrorAction SilentlyContinue
try { & $launcher --discord $root $dll } finally { Remove-Item Env:PHOENIX_HOME -ErrorAction SilentlyContinue }
