$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed"
    }

    $destination = Join-Path $env:LOCALAPPDATA "Programs\loq-rgb"
    New-Item -ItemType Directory -Force -Path $destination | Out-Null
    Copy-Item (Join-Path $root "target\release\loq-rgb.exe") (Join-Path $destination "loq-rgb.exe") -Force

    $executable = Join-Path $destination "loq-rgb.exe"
    & $executable install-startup
    if ($LASTEXITCODE -ne 0) {
        throw "install-startup failed"
    }

    Write-Host ""
    Write-Host "Installed loq-rgb to $destination"
    Write-Host "Run: $executable gui"
} finally {
    Pop-Location
}
