@echo off
net session >nul 2>&1
if %errorlevel% neq 0 (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
netsh advfirewall firewall delete rule name="PulseLink Studio UDP" >nul 2>&1
netsh advfirewall firewall delete rule name="PulseLink Studio Dock" >nul 2>&1
netsh advfirewall firewall add rule name="PulseLink Studio UDP" dir=in action=allow protocol=UDP localport=48200-48204,48209 profile=any
netsh advfirewall firewall add rule name="PulseLink Studio Dock" dir=in action=allow protocol=TCP localport=48280 profile=any
echo [OK] Opened PulseLink Studio UDP 48200-48204, 48209 & Dock TCP 48280 on Private & Public networks.
pause
