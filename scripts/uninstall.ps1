$ErrorActionPreference = "Stop"

$destination = Join-Path $env:LOCALAPPDATA "Programs\loq-rgb"
$executable = Join-Path $destination "loq-rgb.exe"

if (Test-Path $executable) {
    & $executable uninstall-startup
}

$shortcutPath = Join-Path ([Environment]::GetFolderPath("Programs")) "LOQ RGB Control.lnk"
Remove-Item $shortcutPath -Force -ErrorAction SilentlyContinue

Remove-Item $destination -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Removed $destination"
Write-Host "Configuration remains in $(Join-Path $env:APPDATA 'loq-rgb')"
