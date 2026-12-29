#Requires -Version 5.1
<#
.SYNOPSIS
    Audita las DLL importadas por los ejecutables PE32+ de Navaja-Rust (Windows PowerShell 5.1+).
.DESCRIPTION
    Lee directamente la tabla de importaciones PE desde disco sin depender de dumpbin ni herramientas
    externas. Falla si aparece una DLL fuera de Windows 10/11 inbox salvo `vcruntime140.dll` cuando
    se indica `-AllowAppLocalVcruntime` y la DLL esta presente junto al ejecutable.
.EXAMPLE
    pwsh -File scripts/audit-imports.ps1 -Path dist -AllowAppLocalVcruntime
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Path,
    [switch]$AllowAppLocalVcruntime
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$InboxDlls = @(
    "advapi32.dll", "bcrypt.dll", "bcryptprimitives.dll", "combase.dll", "comctl32.dll",
    "comdlg32.dll", "crypt32.dll", "d2d1.dll", "d3d11.dll", "d3d12.dll", "dcomp.dll",
    "dwmapi.dll", "dwrite.dll", "dxgi.dll", "gdi32.dll", "imm32.dll", "kernel32.dll",
    "kernelbase.dll", "mfplat.dll", "mfreadwrite.dll", "msimg32.dll", "ntdll.dll",
    "ole32.dll", "oleaut32.dll", "propsys.dll", "rpcrt4.dll", "secur32.dll", "shcore.dll",
    "shell32.dll", "shlwapi.dll", "ucrtbase.dll", "user32.dll", "uxtheme.dll",
    "version.dll", "windowscodecs.dll", "winmm.dll", "ws2_32.dll"
)

function Get-PeImports([string]$ExePath) {
    $bytes = [System.IO.File]::ReadAllBytes($ExePath)
    if ($bytes.Length -lt 64 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
        throw "No es un binario PE valido: $ExePath"
    }
    $pe = [BitConverter]::ToUInt32($bytes, 0x3C)
    if ($bytes[$pe] -ne 0x50 -or $bytes[$pe + 1] -ne 0x45) {
        throw "Cabecera PE invalida: $ExePath"
    }
    $nsec = [BitConverter]::ToUInt16($bytes, $pe + 6)
    $optSz = [BitConverter]::ToUInt16($bytes, $pe + 20)
    $opt = $pe + 24
    $magic = [BitConverter]::ToUInt16($bytes, $opt)
    $ddOff = $opt + $(if ($magic -eq 0x20B) { 112 } else { 96 })
    $impRva = [BitConverter]::ToUInt32($bytes, $ddOff + 8)
    if ($impRva -eq 0) { return @() }

    $secOff = $opt + $optSz
    $secs = @()
    for ($i = 0; $i -lt $nsec; $i++) {
        $s = $secOff + $i * 40
        $vsz = [BitConverter]::ToUInt32($bytes, $s + 8)
        $vrva = [BitConverter]::ToUInt32($bytes, $s + 12)
        $rsz = [BitConverter]::ToUInt32($bytes, $s + 16)
        $rptr = [BitConverter]::ToUInt32($bytes, $s + 20)
        $secs += [PSCustomObject]@{ VRva = $vrva; Size = [Math]::Max($vsz, $rsz); RPtr = $rptr }
    }

    function RvaToOff([uint32]$rva) {
        foreach ($sec in $secs) {
            if ($rva -ge $sec.VRva -and $rva -lt ($sec.VRva + $sec.Size)) {
                return [int]($sec.RPtr + ($rva - $sec.VRva))
            }
        }
        return -1
    }

    $off = RvaToOff $impRva
    if ($off -lt 0) { throw "No se pudo resolver RVA de importaciones en $ExePath" }
    $dlls = New-Object System.Collections.Generic.List[string]
    while ($off + 20 -le $bytes.Length) {
        $nameRva = [BitConverter]::ToUInt32($bytes, $off + 12)
        if ($nameRva -eq 0) { break }
        $noff = RvaToOff $nameRva
        if ($noff -lt 0) { break }
        $end = $noff
        while ($end -lt $bytes.Length -and $bytes[$end] -ne 0) { $end++ }
        $dlls.Add([System.Text.Encoding]::ASCII.GetString($bytes, $noff, $end - $noff))
        $off += 20
    }
    return $dlls.ToArray()
}

$targets = @()
if (Test-Path -LiteralPath $Path -PathType Leaf) {
    $targets = @((Resolve-Path -LiteralPath $Path).Path)
} elseif (Test-Path -LiteralPath $Path -PathType Container) {
    $targets = @(Get-ChildItem -LiteralPath $Path -Filter "*.exe" -File | Select-Object -ExpandProperty FullName)
} else {
    throw "Ruta no encontrada: $Path"
}

if ($targets.Count -eq 0) { throw "No se encontraron ejecutables .exe en $Path" }

$failed = $false
foreach ($exe in $targets) {
    $dir = Split-Path -Parent $exe
    $imports = Get-PeImports $exe
    Write-Host ("=== {0} ({1} DLLs) ===" -f (Split-Path -Leaf $exe), $imports.Count) -ForegroundColor Cyan
    foreach ($dll in $imports) {
        $low = $dll.ToLowerInvariant()
        if ($low.StartsWith("api-ms-win-") -or $low.StartsWith("ext-ms-win-") -or ($InboxDlls -contains $low)) {
            Write-Host ("  [OK]   {0}" -f $dll) -ForegroundColor DarkGreen
        } elseif ($AllowAppLocalVcruntime -and $low -eq "vcruntime140.dll") {
            $bundled = Join-Path $dir "vcruntime140.dll"
            if (Test-Path -LiteralPath $bundled -PathType Leaf) {
                Write-Host ("  [OK]   {0} (empaquetada junto al .exe)" -f $dll) -ForegroundColor Green
            } else {
                Write-Host ("  [FAIL] {0} importada pero falta junto al .exe en {1}" -f $dll, $dir) -ForegroundColor Red
                $failed = $true
            }
        } else {
            Write-Host ("  [FAIL] {0} no es DLL inbox de Windows" -f $dll) -ForegroundColor Red
            $failed = $true
        }
    }
}

if ($failed) {
    throw "Auditoria de importaciones PE fallida."
}
Write-Host "Auditoria PE OK." -ForegroundColor Green
