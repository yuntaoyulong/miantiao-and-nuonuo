@echo off
setlocal
set "Action=Stop"
if /i "%~1"=="uninstall" set "Action=Uninstall"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy RemoteSigned -File "%~dp0Live.ps1" -Action %Action%
exit /b %ERRORLEVEL%
