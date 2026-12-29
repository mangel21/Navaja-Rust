<#
.SYNOPSIS
    Instalador portable sin permisos de administrador para Navaja-Rust (CLI + App de escritorio).
.DESCRIPTION
    Funciona en Windows PowerShell 5.1 y en PowerShell 7. Este archivo se guarda en UTF-8 con BOM:
    sin el BOM, PowerShell 5.1 lee mal los acentos.
.PARAMETER Idioma
    Idioma de los mensajes y del menú contextual: "es" (por defecto) o "en".
.EXAMPLE
    scripts\instalar.cmd
    scripts\instalar.cmd -Escritorio -MenuContextual -InicioRapido
    scripts\instalar.cmd -Idioma en -MenuContextual
    scripts\instalar.cmd -Desinstalar
#>
param(
    [string]$Destino = "$env:LOCALAPPDATA\Programs\Navaja-Rust",
    [ValidateSet("es", "en")]
    [string]$Idioma = "es",
    [switch]$Escritorio,
    [switch]$MenuContextual,
    [switch]$InicioRapido,
    [switch]$SoloCarpeta,
    [switch]$Desinstalar
)

$ErrorActionPreference = "Stop"

$Textos = @{
    es = @{
        Compilando   = "Compilando Navaja-Rust en modo release..."
        ErrorCargo   = "cargo build ha fallado (código {0})."
        SinBinarios  = "No se encontraron navaja.exe / navaja-desktop.exe ni cargo en PATH. Descarga la release portable o instala Rust."
        Cerrando     = "Cerrando Navaja, que estaba abierta..."
        Instalada    = "Navaja-Rust instalada en: {0}"
        AyudaCli     = "  CLI: navaja --help (abre una terminal nueva para refrescar PATH)"
        AyudaGui     = "  App: {0}"
        Desinstalada = "Navaja-Rust desinstalada limpiamente."
        Restos       = "No se pudo borrar «{0}». Cierra Navaja y vuelve a ejecutar la desinstalación."
        Conservada   = "Se conserva «{0}»: contiene archivos que no son de Navaja."
        DescMenu     = "Navaja (Rust) - Explora, ve y convierte archivos en local"
        DescInicio   = "Precarga en bandeja de Navaja (Rust)"
        AbrirCon     = "Abrir con Navaja (Rust)"
    }
    en = @{
        Compilando   = "Building Navaja-Rust in release mode..."
        ErrorCargo   = "cargo build failed (code {0})."
        SinBinarios  = "navaja.exe / navaja-desktop.exe were not found and cargo is not in PATH. Download the portable release or install Rust."
        Cerrando     = "Closing Navaja, which was running..."
        Instalada    = "Navaja-Rust installed in: {0}"
        AyudaCli     = "  CLI: navaja --help (open a new terminal to refresh PATH)"
        AyudaGui     = "  App: {0}"
        Desinstalada = "Navaja-Rust was cleanly uninstalled."
        Restos       = "Could not delete '{0}'. Close Navaja and run the uninstaller again."
        Conservada   = "Keeping '{0}': it contains files that do not belong to Navaja."
        DescMenu     = "Navaja (Rust) - Browse, view and convert files locally"
        DescInicio   = "Preloads Navaja (Rust) in the tray"
        AbrirCon     = "Open with Navaja (Rust)"
    }
}
$T = $Textos[$Idioma]

$Destino = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destino)
$RepoRoot = Split-Path -Parent $PSScriptRoot
$StartMenuDir = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs"
$StartupDir = Join-Path $StartMenuDir "Startup"
$DesktopDir = [Environment]::GetFolderPath("Desktop")
$Binarios = @("navaja.exe", "navaja-desktop.exe")
$Accesos = @(
    (Join-Path $StartMenuDir "Navaja (Rust).lnk"),
    (Join-Path $DesktopDir "Navaja (Rust).lnk"),
    (Join-Path $StartupDir "Navaja (Rust) - Inicio rapido.lnk")
)
# API de .NET y no el proveedor HKCU: del registro: este trata el "*" de la clave como comodín.
$ClavesMenu = @("Software\Classes\*\shell\NavajaRustOpen", "Software\Classes\Directory\shell\NavajaRustOpen")

# Edita el PATH de usuario sin expandir las variables (%USERPROFILE%...) que ya contenga.
function Update-UserPath([string]$Dir, [bool]$Add) {
    $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey("Environment")
    try {
        $cur = [string]$key.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        $kind = [Microsoft.Win32.RegistryValueKind]::ExpandString
        if ($key.GetValueNames() -contains "Path") { $kind = $key.GetValueKind("Path") }
        $all = @($cur -split ';' | Where-Object { $_ })
        $others = @($all | Where-Object {
            [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') -ine $Dir.TrimEnd('\')
        })
        $present = $others.Count -ne $all.Count
        if ($present -eq $Add) { return }
        if ($Add) { $others += $Dir }
        $key.SetValue("Path", ($others -join ';'), $kind)
    } finally {
        $key.Close()
    }
    # Borrar una variable inexistente solo avisa a Windows (WM_SETTINGCHANGE) del PATH nuevo.
    [Environment]::SetEnvironmentVariable("NavajaRustPathRefresh", $null, "User")
}

function New-Shortcut([string]$LnkPath, [string]$Target, [string]$Arguments, [string]$WorkDir, [string]$Desc) {
    New-Item -ItemType Directory -Path (Split-Path -Parent $LnkPath) -Force | Out-Null
    $shell = New-Object -ComObject WScript.Shell
    $sc = $shell.CreateShortcut($LnkPath)
    $sc.TargetPath = $Target
    $sc.Arguments = $Arguments
    $sc.WorkingDirectory = $WorkDir
    $sc.Description = $Desc
    $sc.IconLocation = "$Target,0"
    $sc.Save()
}

# Un .exe en uso (p. ej. precargado en la bandeja) no se puede sobrescribir ni borrar.
function Stop-InstalledNavaja {
    $paths = $Binarios | ForEach-Object { Join-Path $Destino $_ }
    $running = @(Get-Process -Name "navaja", "navaja-desktop" -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and ($paths -contains $_.Path) })
    if ($running.Count -eq 0) { return }
    Write-Host $T.Cerrando -ForegroundColor Cyan
    $running | Stop-Process -Force -ErrorAction SilentlyContinue
    $running | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
}

if ($Desinstalar) {
    Stop-InstalledNavaja
    $restos = @($Binarios | ForEach-Object { Join-Path $Destino $_ })
    if (-not $SoloCarpeta) {
        Update-UserPath $Destino $false
        foreach ($clave in $ClavesMenu) {
            [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($clave, $false)
        }
        $restos += $Accesos
    }
    foreach ($ruta in $restos) {
        if (Test-Path -LiteralPath $ruta) {
            Remove-Item -LiteralPath $ruta -Force -ErrorAction SilentlyContinue
        }
    }
    $pendientes = @($restos | Where-Object { Test-Path -LiteralPath $_ })
    if ($pendientes.Count -gt 0) {
        $pendientes | ForEach-Object { Write-Host ($T.Restos -f $_) -ForegroundColor Red }
        exit 1
    }
    # Solo se borra la carpeta si queda vacía: -Destino puede ser una carpeta con cosas del usuario.
    if (Test-Path -LiteralPath $Destino) {
        if (@(Get-ChildItem -LiteralPath $Destino -Force).Count -eq 0) {
            Remove-Item -LiteralPath $Destino -Force
        } else {
            Write-Host ($T.Conservada -f $Destino) -ForegroundColor Yellow
        }
    }
    Write-Host $T.Desinstalada -ForegroundColor Green
    exit 0
}

# Binarios junto al script (ZIP portable) o ya compilados en target\release.
$origen = @($PSScriptRoot, $RepoRoot, (Join-Path $RepoRoot "target\release")) | Where-Object {
    $dir = $_
    @($Binarios | Where-Object { -not (Test-Path -LiteralPath (Join-Path $dir $_)) }).Count -eq 0
} | Select-Object -First 1

if (-not $origen) {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw $T.SinBinarios }
    Write-Host $T.Compilando -ForegroundColor Cyan
    Push-Location -LiteralPath $RepoRoot
    try {
        # En PowerShell 5.1, con "Stop", el progreso de cargo por stderr redirigido abortaría.
        $ErrorActionPreference = "Continue"
        cargo build --release --workspace
        if ($LASTEXITCODE -ne 0) { throw ($T.ErrorCargo -f $LASTEXITCODE) }
    } finally {
        $ErrorActionPreference = "Stop"
        Pop-Location
    }
    $origen = Join-Path $RepoRoot "target\release"
}

New-Item -ItemType Directory -Path $Destino -Force | Out-Null
if ((Resolve-Path -LiteralPath $origen).ProviderPath.TrimEnd('\') -ine $Destino.TrimEnd('\')) {
    Stop-InstalledNavaja
    foreach ($exe in $Binarios) {
        Copy-Item -LiteralPath (Join-Path $origen $exe) -Destination (Join-Path $Destino $exe) -Force
    }
}

$guiDst = Join-Path $Destino "navaja-desktop.exe"
if (-not $SoloCarpeta) {
    Update-UserPath $Destino $true
    New-Shortcut $Accesos[0] $guiDst "" $Destino $T.DescMenu
    if ($Escritorio) {
        New-Shortcut $Accesos[1] $guiDst "" $Destino $T.DescMenu
    }
    if ($InicioRapido) {
        New-Shortcut $Accesos[2] $guiDst "--precargar" $Destino $T.DescInicio
    }
    if ($MenuContextual) {
        foreach ($clave in $ClavesMenu) {
            $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey($clave)
            $cmd = $key.CreateSubKey("command")
            $key.SetValue("", $T.AbrirCon)
            $key.SetValue("Icon", "`"$guiDst`",0")
            $cmd.SetValue("", "`"$guiDst`" --abrir `"%1`"")
            $cmd.Close()
            $key.Close()
        }
    }
}

Write-Host ($T.Instalada -f $Destino) -ForegroundColor Green
Write-Host $T.AyudaCli
Write-Host ($T.AyudaGui -f $guiDst)
