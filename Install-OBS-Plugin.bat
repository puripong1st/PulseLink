@echo off
set "SRC=%~dp0pulselink-obs.dll"
if not exist "%SRC%" set "SRC=%~dp0dist\pulselink-obs.dll"
if not exist "%SRC%" (
    echo [ERROR] Could not find pulselink-obs.dll.
    pause
    exit /b 1
)
set "DST=C:\ProgramData\obs-studio\plugins\pulselink-obs\bin\64bit"
mkdir "%DST%" 2>nul
copy /Y "%SRC%" "%DST%\pulselink-obs.dll"
if %errorlevel% equ 0 (
    echo [OK] Installed pulselink-obs.dll to %DST%
    echo Restart OBS Studio and add sources: "PulseLink Audio Receiver" / "PulseLink Camera Receiver"
) else (
    echo [ERROR] Close OBS Studio before installing the plugin.
)
pause
