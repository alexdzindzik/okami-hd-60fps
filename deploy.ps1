param(
    [switch]$Uninstall,
    [string]$GameDir = ""
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($GameDir)) {
    $Candidates = @(
        "J:\SteamLibrary\steamapps\common\Okami",
        "C:\Program Files (x86)\Steam\steamapps\common\Okami"
    )
    $Found = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($Found) {
        $GameDir = $Found
    } else {
        $GameDir = "C:\Program Files (x86)\Steam\steamapps\common\Okami"
    }
}

$TargetDll = Join-Path $GameDir "dinput8.dll"

if ($Uninstall) {
    if (Test-Path $TargetDll) {
        Remove-Item -Force $TargetDll
        Write-Host "Removido: $TargetDll" -ForegroundColor Yellow
    } else {
        Write-Host "Nada para remover em $TargetDll" -ForegroundColor Gray
    }
    $IniPath = Join-Path $GameDir "okami_60fps.ini"
    if (Test-Path $IniPath) {
        Write-Host "Config preservado em: $IniPath" -ForegroundColor Gray
    }
    exit 0
}

Push-Location $PSScriptRoot
try {
    Write-Host "Compilando dinput8.dll (release)..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release falhou com codigo $LASTEXITCODE"
    }

    $BuiltDll = Join-Path $PSScriptRoot "target\release\dinput8.dll"
    if (-not (Test-Path $BuiltDll)) {
        throw "DLL nao encontrada em $BuiltDll"
    }

    if (-not (Test-Path $GameDir)) {
        throw "Pasta do jogo nao encontrada: $GameDir"
    }

    Copy-Item -Force $BuiltDll $TargetDll
    Write-Host "Deploy concluido: $TargetDll" -ForegroundColor Green
} finally {
    Pop-Location
}
