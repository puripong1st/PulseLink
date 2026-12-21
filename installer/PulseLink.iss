#define MyAppName "PulseLink"
#define MyAppVersion "2.1.1"
#define MyAppPublisher "puripong1st"
#define MyAppURL "https://github.com/puripong1st/PulseLink"

[Setup]
AppId={{8C92A4F1-7B2E-4D63-9F1A-6E45D091B82A}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
SetupIconFile=..\assets\pulselink.ico
OutputDir=..\dist
OutputBaseFilename=PulseLink-Setup-v{#MyAppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Types]
Name: "gaming"; Description: "Gaming PC Mode (PulseLink Studio + Auto Firewall)"
Name: "streaming"; Description: "Streaming PC Mode (OBS Studio Plugin + Auto Firewall)"
Name: "both"; Description: "Full Suite (Both Gaming PC App & OBS Studio Plugin)"
Name: "custom"; Description: "Custom installation"; Flags: iscustom

[Components]
Name: "gaming"; Description: "PulseLink Studio (Gaming PC 4-Bus Per-App, Audio Return & Mic Sender)"; Types: gaming both custom
Name: "streaming"; Description: "PulseLink OBS Plugin (pulselink-obs.dll for OBS Studio 30-33+)"; Types: streaming both custom
Name: "firewall"; Description: "Configure Windows Firewall Rules (Private & Public LAN)"; Types: gaming streaming both custom

[Tasks]
Name: "desktopicon"; Description: "Create a Desktop shortcut for PulseLink Studio"; GroupDescription: "Additional icons:"; Components: gaming
Name: "autostart"; Description: "Start PulseLink Studio minimized to System Tray with Windows"; GroupDescription: "Startup:"; Components: gaming; Flags: unchecked

[Files]
Source: "..\dist\PulseLinkStudio.exe"; DestDir: "{app}"; Components: gaming; Flags: ignoreversion
Source: "..\docs\GUIDE-TH.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\docs\GUIDE-EN.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\pulselink-obs.dll"; DestDir: "{commonappdata}\obs-studio\plugins\pulselink-obs\bin\64bit"; Components: streaming; Flags: ignoreversion

[Icons]
Name: "{group}\PulseLink Studio"; Filename: "{app}\PulseLinkStudio.exe"; Components: gaming
Name: "{autodesktop}\PulseLink Studio"; Filename: "{app}\PulseLinkStudio.exe"; Components: gaming; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "PulseLinkStudio"; ValueData: """{app}\PulseLinkStudio.exe"" --minimized"; Components: gaming; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "netsh.exe"; Parameters: "advfirewall firewall delete rule name=""PulseLink UDP Audio"""; Components: firewall; Flags: runhidden
Filename: "netsh.exe"; Parameters: "advfirewall firewall add rule name=""PulseLink UDP Audio"" dir=in action=allow protocol=UDP localport=48200-48204,48209 profile=any"; Components: firewall; Flags: runhidden
Filename: "netsh.exe"; Parameters: "advfirewall firewall delete rule name=""PulseLink Studio Dock"""; Components: gaming and firewall; Flags: runhidden
Filename: "netsh.exe"; Parameters: "advfirewall firewall add rule name=""PulseLink Studio Dock"" dir=in action=allow protocol=TCP localport=48280 profile=any"; Components: gaming and firewall; Flags: runhidden
Filename: "{app}\PulseLinkStudio.exe"; Description: "Launch PulseLink Studio now"; Components: gaming; Flags: nowait postinstall skipifsilent
