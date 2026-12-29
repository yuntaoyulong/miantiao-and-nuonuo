@echo off
setlocal
call "%~dp0Live\Stop.cmd" uninstall
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0PawSprint.ps1" -Action Uninstall
if errorlevel 1 (
    pause
    exit /b 1
)
exit /b 0
