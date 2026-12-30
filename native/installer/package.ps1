param([string]$MakeNSIS = "makensis.exe")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw "Cargo metadata failed" }
    $version = ($metadata.packages | Where-Object name -eq "assistant-native").version
    $binary = Join-Path $metadata.target_directory "release\assistant-native.exe"
    cargo build --release --locked
    if ($LASTEXITCODE) { throw "Cargo build failed" }
    & $MakeNSIS "/DVERSION=$version" "/DBINARY=$binary" "installer\setup.nsi"
    if ($LASTEXITCODE) { throw "NSIS packaging failed" }
    Get-FileHash "$PSScriptRoot\assistant-native_$($version)_windows_x64-setup.exe"
} finally { Pop-Location }
