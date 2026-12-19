# Genera el instalador .msi (por usuario, sin admin). Requiere WiX Toolset 3.x (candle.exe / light.exe).
#   .\installer\build-msi.ps1                      # usa WiX del PATH o de $env:WIX
#   .\installer\build-msi.ps1 -Wix C:\ruta\wix\bin
param([string]$Wix = "", [string]$Out = "target\Tcron.msi")
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
if (-not $Wix) { $Wix = if ($env:WIX) { Join-Path $env:WIX "bin" } else { Split-Path (Get-Command candle.exe).Source } }
$ver = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
cargo build --release
if ($LASTEXITCODE -ne 0) { throw "cargo build falló" }
$obj = "target\wix"; New-Item -ItemType Directory -Force $obj | Out-Null
& "$Wix\candle.exe" -nologo -arch x64 -dVersion="$ver.0" -dExePath="$((Resolve-Path target\release\tcron.exe).Path)" -out "$obj\" installer\tcron.wxs
if ($LASTEXITCODE -ne 0) { throw "candle falló" }
Push-Location installer
& "$Wix\light.exe" -nologo -ext "$Wix\WixUIExtension.dll" -sice:ICE38 -sice:ICE64 -sice:ICE91 -cultures:es-es -out "..\$Out" "..\$obj\tcron.wixobj"
$code = $LASTEXITCODE
Pop-Location
if ($code -ne 0) { throw "light falló" }
Write-Host "OK: $Out"
