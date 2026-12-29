@echo off
setlocal
rem Doble clic o consola: instala Navaja sin pwsh ni cambiar ExecutionPolicy.
rem PSModulePath heredado de PowerShell 7 rompe los modulos de Windows PowerShell 5.1.
set "PSModulePath="
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0instalar.ps1" %*
set "CODIGO=%ERRORLEVEL%"
if "%~1"=="" pause
exit /b %CODIGO%
