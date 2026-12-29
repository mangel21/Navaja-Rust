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
        EnUso        = "Navaja sigue en uso. Espera a que termine el trabajo, sal también desde la bandeja y vuelve a intentarlo."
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
        EnUso        = "Navaja is running. Wait for work to finish, quit the app from the tray and try again."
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

# Las dos variantes pueden compartir un destino. Solo gestionamos la copia de
# vcruntime que pusimos allí y que nadie ha cambiado desde entonces.
$RuntimePath = Join-Path $Destino "vcruntime140.dll"
$RuntimeReceipt = Join-Path $Destino ".navaja-vcruntime140.sha256"

function Test-NavajaRuntime {
    if (-not (Test-Path -LiteralPath $RuntimeReceipt -PathType Leaf)) { return $false }
    if (-not (Test-Path -LiteralPath $RuntimePath -PathType Leaf)) { return $false }
    $hash = (Get-FileHash -LiteralPath $RuntimePath -Algorithm SHA256).Hash
    return $hash -eq [IO.File]::ReadAllText($RuntimeReceipt).Trim()
}

function Install-NavajaRuntime([string]$Source) {
    if (-not $Source -or -not (Test-Path -LiteralPath $Source -PathType Leaf)) { return }
    if ($Source -ieq $RuntimePath) { return }
    if (Test-Path -LiteralPath $RuntimePath) {
        if (-not (Test-NavajaRuntime)) { return }
        if ((Get-Item -LiteralPath $RuntimePath).VersionInfo.FileVersionRaw -ge (Get-Item -LiteralPath $Source).VersionInfo.FileVersionRaw) { return }
    }
    Copy-Item -LiteralPath $Source -Destination $RuntimePath -Force
    [IO.File]::WriteAllText($RuntimeReceipt, (Get-FileHash -LiteralPath $RuntimePath -Algorithm SHA256).Hash)
}

function Remove-NavajaRuntime {
    foreach ($name in "navaja.exe", "navaja-desktop.exe", "navaja-blood.exe", "navaja-blood-ui.exe") {
        if (Test-Path -LiteralPath (Join-Path $Destino $name)) { return }
    }
    if (Test-NavajaRuntime) {
        Remove-Item -LiteralPath $RuntimePath -Force
        Remove-Item -LiteralPath $RuntimeReceipt -Force
    }
}

function Assert-NavajaIdle {
    $paths = $Binarios | ForEach-Object { Join-Path $Destino $_ }
    foreach ($proc in Get-Process -Name "navaja", "navaja-desktop" -ErrorAction SilentlyContinue) {
        if ($proc.Path -and ($paths -contains $proc.Path)) { throw $T.EnUso }
    }
}

$guiDst = Join-Path $Destino "navaja-desktop.exe"
if ($Desinstalar) {
    Assert-NavajaIdle
    $restos = @($Binarios | ForEach-Object { Join-Path $Destino $_ })
    if (-not $SoloCarpeta) {
        Update-UserPath $Destino $false
        foreach ($clave in $ClavesMenu) {
            $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("$clave\command")
            if ($null -eq $key) { continue }
            try { $own = $key.GetValue("") -eq ('"{0}" --abrir "%1"' -f $guiDst) } finally { $key.Dispose() }
            if ($own) { [Microsoft.Win32.Registry]::CurrentUser.DeleteSubKeyTree($clave, $false) }
        }
        foreach ($link in $Accesos) {
            if (Test-Path -LiteralPath $link -PathType Leaf) {
                $shell = New-Object -ComObject WScript.Shell
                if ($shell.CreateShortcut($link).TargetPath -ieq $guiDst) { $restos += $link }
            }
        }
    }
    foreach ($ruta in $restos) {
        if (Test-Path -LiteralPath $ruta -PathType Leaf) {
            Remove-Item -LiteralPath $ruta -Force -ErrorAction SilentlyContinue
        }
    }
    $pendientes = @($restos | Where-Object { Test-Path -LiteralPath $_ })
    if ($pendientes.Count -gt 0) {
        $pendientes | ForEach-Object { Write-Host ($T.Restos -f $_) -ForegroundColor Red }
        exit 1
    }
    Remove-NavajaRuntime
    # Solo se borra la carpeta si queda vacía: -Destino puede ser una carpeta con cosas del usuario.
    if (Test-Path -LiteralPath $Destino) {
        if (@(Get-ChildItem -LiteralPath $Destino -Force).Count -eq 0) {
            [IO.Directory]::Delete($Destino, $false)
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

[void][IO.Directory]::CreateDirectory($Destino)
if ((Resolve-Path -LiteralPath $origen).ProviderPath.TrimEnd('\') -ine $Destino.TrimEnd('\')) {
    Assert-NavajaIdle
    foreach ($exe in $Binarios) {
        Copy-Item -LiteralPath (Join-Path $origen $exe) -Destination (Join-Path $Destino $exe) -Force
    }
    Install-NavajaRuntime (Join-Path $origen "vcruntime140.dll")
}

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
