@echo off
setlocal
pwsh.exe -NoProfile -File "%~dp0Start-Preview.ps1"
if errorlevel 1 pause
endlocal
