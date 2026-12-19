@echo off
setlocal
pwsh.exe -NoProfile -File "%~dp0Switch-Dock.ps1" -Mode Restore
if errorlevel 1 pause
endlocal

