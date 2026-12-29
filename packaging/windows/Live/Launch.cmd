@echo off
setlocal
start "" /min "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -STA -WindowStyle Hidden -ExecutionPolicy RemoteSigned -File "%~dp0Live.ps1" -Action Run
exit /b %ERRORLEVEL%
