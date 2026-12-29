@echo off
setlocal
set "PawSize=64"
if "%~1"=="32" set "PawSize=32"
if "%~1"=="48" set "PawSize=48"
if "%~1"=="96" set "PawSize=96"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy RemoteSigned -File "%~dp0PawSprint.ps1" -Action Install -Size %PawSize%
if errorlevel 1 (
    pause
    exit /b 1
)
call "%~dp0Live\Launch.cmd"
exit /b %errorlevel%
