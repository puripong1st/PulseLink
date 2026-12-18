@echo off
net session >nul 2>&1
if %errorlevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
netsh advfirewall firewall delete rule name="PulseLink OBS UDP" >nul 2>&1
netsh advfirewall firewall add rule name="PulseLink OBS UDP" dir=in action=allow protocol=UDP localport=48200-48204,48209 profile=any
echo [OK] Opened PulseLink UDP 48200-48204, 48209 on Private & Public networks.
pause
