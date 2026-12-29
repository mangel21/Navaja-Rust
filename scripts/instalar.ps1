<#
.SYNOPSIS
    Instalador portable sin permisos de administrador para Navaja-Rust (CLI + App de escritorio).
.EXAMPLE
    pwsh -File scripts\instalar.ps1
    pwsh -File scripts\instalar.ps1 -Escritorio -MenuContextual -InicioRapido
    pwsh -File scripts\instalar.ps1 -Desinstalar
#>
param(
    [string]$Destino = "$env:LOCALAPPDATA\Programs\Navaja-Rust",
    [switch]$Escritorio,
    [switch]$MenuContextual,
    [switch]$InicioRapido,
    [switch]$SoloCarpeta,
    [switch]$Desinstalar
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$StartupDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Startup"
$DesktopDir = [Environment]::GetFolderPath("Desktop")

function Remove-FromUserPath([string]$Dir) {
    $cur = [Environment]::GetEnvironmentVariable("Path", "User")
    if (-not $cur) { return }
    $parts = $cur -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ine $Dir.TrimEnd('\')) }
    [Environment]::SetEnvironmentVariable("Path", ($parts -join ';'), "User")
}

function Add-ToUserPath([string]$Dir) {
    $cur = [Environment]::GetEnvironmentVariable("Path", "User")
    $parts = @()
    if ($cur) { $parts = $cur -split ';' | Where-Object { $_ } }
    if (-not ($parts | Where-Object { $_.TrimEnd('\') -ieq $Dir.TrimEnd('\') })) {
        $parts += $Dir
        [Environment]::SetEnvironmentVariable("Path", ($parts -join ';'), "User")
    }
}

function New-Shortcut([string]$LnkPath, [string]$Target, [string]$Args, [string]$WorkDir, [string]$Desc) {
    $shell = New-Object -ComObject WScript.Shell
    $sc = $shell.CreateShortcut($LnkPath)
    $sc.TargetPath = $Target
    if ($Args) { $sc.Arguments = $Args }
    if ($WorkDir) { $sc.WorkingDirectory = $WorkDir }
    $sc.Description = $Desc
    $sc.IconLocation = "$Target,0"
    $sc.Save()
}

if ($Desinstalar) {
    if (-not $SoloCarpeta) {
        Remove-FromUserPath $Destino
        Remove-Item (Join-Path $StartMenuDir "Navaja (Rust).lnk") -Force -ErrorAction SilentlyContinue
        Remove-Item (Join-Path $DesktopDir "Navaja (Rust).lnk") -Force -ErrorAction SilentlyContinue
        Remove-Item (Join-Path $StartupDir "Navaja (Rust) - Inicio rapido.lnk") -Force -ErrorAction SilentlyContinue
        Remove-Item "HKCU:\Software\Classes\*\shell\NavajaRustOpen" -Recurse -Force -ErrorAction SilentlyContinue
        Remove-Item "HKCU:\Software\Classes\Directory\shell\NavajaRustOpen" -Recurse -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $Destino) {
        Remove-Item $Destino -Recurse -Force -ErrorAction SilentlyContinue
    }
    Write-Host "Navaja-Rust desinstalada limpiamente." -ForegroundColor Green
    exit 0
}

# Localizar binarios (ya compilados junto al script o en target\release)
$candidates = @(
    $PSScriptRoot,
    $RepoRoot,
    (Join-Path $RepoRoot "target\release")
)
$cliSrc = $candidates | ForEach-Object { Join-Path $_ "navaja.exe" } | Where-Object { Test-Path $_ } | Select-Object -First 1
$guiSrc = $candidates | ForEach-Object { Join-Path $_ "navaja-desktop.exe" } | Where-Object { Test-Path $_ } | Select-Object -First 1

if (-not $cliSrc -or -not $guiSrc) {
    if (Get-Command cargo -ErrorAction SilentlyContinue) {
        Write-Host "Compilando Navaja-Rust en modo release..." -ForegroundColor Cyan
        Push-Location $RepoRoot
        try {
            cargo build --release --workspace
        } finally {
            Pop-Location
        }
        $cliSrc = Join-Path $RepoRoot "target\release\navaja.exe"
        $guiSrc = Join-Path $RepoRoot "target\release\navaja-desktop.exe"
    } else {
        throw "No se encontraron navaja.exe / navaja-desktop.exe ni cargo en PATH. Descarga la release portable o instala Rust."
    }
}

New-Item -ItemType Directory -Path $Destino -Force | Out-Null
Copy-Item $cliSrc (Join-Path $Destino "navaja.exe") -Force
Copy-Item $guiSrc (Join-Path $Destino "navaja-desktop.exe") -Force

$guiDst = Join-Path $Destino "navaja-desktop.exe"
if (-not $SoloCarpeta) {
    Add-ToUserPath $Destino
    New-Shortcut (Join-Path $StartMenuDir "Navaja (Rust).lnk") $guiDst "" $Destino "Navaja (Rust) - Explora, ve y convierte archivos en local"

    if ($Escritorio) {
        New-Shortcut (Join-Path $DesktopDir "Navaja (Rust).lnk") $guiDst "" $Destino "Navaja (Rust)"
    }
    if ($InicioRapido) {
        New-Shortcut (Join-Path $StartupDir "Navaja (Rust) - Inicio rapido.lnk") $guiDst "--precargar" $Destino "Precarga en bandeja de Navaja (Rust)"
    }
    if ($MenuContextual) {
        foreach ($rootKey in @("HKCU:\Software\Classes\*\shell\NavajaRustOpen", "HKCU:\Software\Classes\Directory\shell\NavajaRustOpen")) {
            New-Item -Path "$rootKey\command" -Force | Out-Null
            Set-ItemProperty -Path $rootKey -Name "(default)" -Value "Abrir con Navaja (Rust)"
            Set-ItemProperty -Path $rootKey -Name "Icon" -Value "`"$guiDst`",0"
            Set-ItemProperty -Path "$rootKey\command" -Name "(default)" -Value "`"$guiDst`" --abrir `"%1`""
        }
    }
}

Write-Host "Navaja-Rust instalada en: $Destino" -ForegroundColor Green
Write-Host "  CLI: navaja --help (abre una terminal nueva para refrescar PATH)"
Write-Host "  GUI: $guiDst"
